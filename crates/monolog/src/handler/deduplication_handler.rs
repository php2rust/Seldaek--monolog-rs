//! `DeduplicationHandler`: a buffer handler that passes its records on
//! only when one of them, of the deduplication level or worse, was not
//! seen in the last seconds. What was seen is kept in a store file, one
//! `timestamp:LEVEL:message` line per record.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/DeduplicationHandler.php

use std::cmp::Ordering;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Seek, Write};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{self, AtomicBool};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fmt};

#[cfg(unix)]
use nix::unistd::geteuid;
use php2rs_compatibility_tools::hash;
use php2rs_compatibility_tools::hash::Output;
use php2rs_compatibility_tools::value::{Thrown, Value, ops};

use super::{
    BufferHandler, FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
};
use crate::{Level, LevelSpec, LogRecord, SharedHandler};

/// `DeduplicationHandler`'s part of `flush()`.
#[derive(Debug)]
pub(super) struct Deduplication {
    store: PathBuf,
    /// `$usesDefaultStore`.
    uses_default_store: bool,
    level: Level,
    time: i64,
    /// An entry older than a day was seen: the store is cleaned after the
    /// flush.
    gc: AtomicBool,
}

/// `time()`.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}

/// `$a <=> $b` with PHP's comparison of a numeric string and a number.
fn compare(text: &[u8], number: i64) -> Ordering {
    ops::compare(&Value::string(text), &Value::Int(number))
}

/// `preg_replace('{[\r\n].*}', '', $message)`: the message up to its
/// first line break.
fn first_line(message: &str) -> &str {
    message
        .find(['\r', '\n'])
        .map_or(message, |end| &message[..end])
}

impl Deduplication {
    /// `buildDeduplicationStoreEntry($record)`.
    fn entry(record: &LogRecord) -> String {
        format!(
            "{}:{}:{}",
            record.datetime.date().get_timestamp(),
            record.level.get_name(),
            first_line(&record.message)
        )
    }

    /// `file($store, FILE_IGNORE_NEW_LINES | FILE_SKIP_EMPTY_LINES)`, or
    /// `None` when there is no store yet.
    fn read_store(&self) -> Option<Vec<Vec<u8>>> {
        let contents = fs::read(&self.store).ok()?;
        Some(
            contents
                .split(|&byte| byte == b'\n')
                .filter(|line| !line.is_empty())
                .map(<[u8]>::to_vec)
                .collect(),
        )
    }

    /// Whether `flush()` skips the deduplication: that beats trusting a
    /// shared temporary file which another user may have put there.
    pub(super) fn is_skipped(&self) -> bool {
        self.uses_default_store && !is_safe_default_store(&self.store)
    }

    /// `isDuplicate($store, $record)`.
    fn is_duplicate(&self, store: &[Vec<u8>], record: &LogRecord) -> bool {
        let timestamp_validity = record.datetime.date().get_timestamp() - self.time;
        // the handler never writes entries this far ahead, so such entries
        // were planted and would suppress forever
        let max_timestamp = now().max(record.datetime.date().get_timestamp()) + self.time;
        let expected_message = first_line(&record.message).as_bytes();
        let yesterday = now() - 86400;
        for line in store.iter().rev() {
            let mut parts = line.splitn(3, |&byte| byte == b':');
            let (Some(timestamp), Some(level), Some(message)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if level == record.level.get_name().as_bytes()
                && message == expected_message
                && compare(timestamp, timestamp_validity) == Ordering::Greater
                && compare(timestamp, max_timestamp) != Ordering::Greater
            {
                return true;
            }
            if compare(timestamp, yesterday) == Ordering::Less {
                self.gc.store(true, atomic::Ordering::Relaxed);
            }
        }
        false
    }

    /// The deduplication part of `flush()`: writes the new entries to the
    /// store, and tells whether the records go to the nested handler.
    /// PHP warns and goes on when the store cannot be written.
    pub(super) fn passthru(&self, records: &[LogRecord]) -> bool {
        let mut store = self.read_store();
        let mut passthru = None;
        for record in records {
            if record.level.value() < self.level.value() {
                continue;
            }
            let pass = passthru == Some(true)
                || store
                    .as_deref()
                    .is_none_or(|store| !self.is_duplicate(store, record));
            passthru = Some(pass);
            if pass {
                let line = Self::entry(record);
                let _ = append_locked(&self.store, format!("{line}\n").as_bytes());
                store.get_or_insert_with(Vec::new).push(line.into_bytes());
            }
        }
        passthru != Some(false)
    }

    /// `collectLogs()`, when an old entry was seen: the entries older
    /// than the deduplication time are removed from the store.
    pub(super) fn collect_logs(&self) -> Result<(), Thrown> {
        if !self.gc.load(atomic::Ordering::Relaxed) || !self.store.exists() {
            return Ok(());
        }
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.store)
            .map_err(|_| {
                Thrown::new(
                    "RuntimeException",
                    format!(
                        "Failed to open file for reading and writing: {}",
                        self.store.display()
                    ),
                    0,
                )
            })?;
        if file.lock().is_err() {
            return Ok(());
        }
        let timestamp_validity = now() - self.time;
        let max_timestamp = now() + self.time;
        let valid: Vec<Vec<u8>> = BufReader::new(&file)
            .split(b'\n')
            .map_while(Result::ok)
            .filter(|line| {
                let timestamp = &line[..line.len().min(10)];
                !line.is_empty()
                    && compare(timestamp, timestamp_validity) != Ordering::Less
                    && compare(timestamp, max_timestamp) != Ordering::Greater
            })
            .collect();
        // PHP ignores write errors here.
        let _ = file.set_len(0).and_then(|()| file.rewind());
        for mut line in valid {
            line.push(b'\n');
            let _ = file.write_all(&line);
        }
        let _ = file.unlock();
        self.gc.store(false, atomic::Ordering::Relaxed);
        Ok(())
    }
}

/// `file_put_contents($path, $data, FILE_APPEND | LOCK_EX)`.
fn append_locked(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        // Windows locks only a file that can be read or written in full.
        .read(true)
        .append(true)
        .open(path)?;
    file.lock()?;
    let written = file.write_all(data);
    file.unlock()?;
    written
}

/// `new DeduplicationHandler(...)`'s options after the handler.
#[derive(Debug, Clone)]
pub struct DeduplicationOptions {
    /// `$deduplicationStore`: the store file; by default one in the
    /// system's temporary directory. On shared hosts, use a path in a
    /// directory only the application's user can write to.
    pub store: Option<PathBuf>,
    /// `$deduplicationLevel`: the least severe level checked.
    pub level: LevelSpec,
    /// `$time`: how long, in seconds, a record counts as a duplicate.
    pub time: i64,
    /// `$bubble`.
    pub bubble: bool,
}

impl Default for DeduplicationOptions {
    fn default() -> Self {
        Self {
            store: None,
            level: Level::Error.into(),
            time: 60,
            bubble: true,
        }
    }
}

/// `new DeduplicationHandler($handler, $deduplicationStore,
/// $deduplicationLevel, $time, $bubble)`: a buffer handler that does not
/// pass on records that it saw in the last seconds.
///
/// It passes its records on only when one of them, of the deduplication level
/// or worse, is new. A store file keeps what was seen, one
/// `timestamp:LEVEL:message` line per record.
pub struct DeduplicationHandler(BufferHandler);

impl fmt::Debug for DeduplicationHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("DeduplicationHandler")
            .field(&self.0)
            .finish()
    }
}

impl DeduplicationHandler {
    /// `new DeduplicationHandler($handler, ...)`;
    /// `Psr\Log\InvalidArgumentException` for an unknown level.
    pub fn new(handler: SharedHandler, options: DeduplicationOptions) -> Result<Self, Thrown> {
        let dedup = Deduplication {
            uses_default_store: options.store.is_none(),
            store: options.store.unwrap_or_else(default_store),
            level: options.level.to_level()?,
            time: options.time,
            gc: AtomicBool::new(false),
        };
        Ok(Self(BufferHandler::deduplicating(
            handler,
            options.bubble,
            dedup,
        )))
    }

    /// The protected `$deduplicationStore`.
    pub fn deduplication_store(&self) -> &Path {
        self.0
            .deduplication()
            .map_or_else(|| Path::new(""), |dedup| &dedup.store)
    }

    /// `flush()`.
    pub fn flush(&self) -> Result<(), Thrown> {
        self.0.flush()
    }

    /// `clear()`.
    pub fn clear(&self) {
        self.0.clear();
    }
}

/// `sys_get_temp_dir() . '/monolog-dedup-' . hash('xxh3', __FILE__) . '-' .
/// $uid . '.log'`, with this Rust file's path. The user id keeps users who
/// share a host from sharing a store.
fn default_store() -> PathBuf {
    let hash = hash::hash(b"xxh3", file!().as_bytes(), Output::Hex).unwrap_or_default();
    env::temp_dir().join(format!(
        "monolog-dedup-{}-{}.log",
        hash.to_string_lossy(),
        user_id()
    ))
}

/// `posix_geteuid()`.
#[cfg(unix)]
fn user_id() -> u32 {
    geteuid().as_raw()
}

/// `(int) getmyuid()`, which is 0 on Windows.
#[cfg(not(unix))]
const fn user_id() -> u32 {
    0
}

/// `isSafeDefaultStore($path)`: not a symbolic link, and (on Unix) not a
/// file of another user.
fn is_safe_default_store(path: &Path) -> bool {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return true;
    };
    if metadata.is_symlink() {
        return false;
    }
    #[cfg(unix)]
    let is_own = metadata.uid() == user_id();
    #[cfg(not(unix))]
    let is_own = true;
    is_own
}

impl HandlerInterface for DeduplicationHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.0.is_handling(record)
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        self.0.handle(record)
    }

    fn close(&self) -> Result<(), Thrown> {
        self.0.close()
    }

    fn reset(&self) {
        self.0.reset();
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        Some(&self.0)
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        Some(&self.0)
    }
}
