//! `DeduplicationHandler`: a buffer handler that passes its records on
//! only when one of them, of the deduplication level or worse, was not
//! seen in the last seconds. What was seen is kept in a store file, one
//! `timestamp:LEVEL:message` line per record.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/DeduplicationHandler.php

use std::cmp::Ordering;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{self, AtomicBool};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fmt};

use md5::{Digest, Md5};
use php_value::{Thrown, Value, ops};

use super::{
    BufferHandler, FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
};
use crate::{Level, LevelSpec, LogRecord, SharedHandler};

/// `DeduplicationHandler`'s part of `flush()`.
#[derive(Debug)]
pub(super) struct Deduplication {
    store: PathBuf,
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

    /// `isDuplicate($store, $record)`.
    fn is_duplicate(&self, store: &[Vec<u8>], record: &LogRecord) -> bool {
        let timestamp_validity = record.datetime.date().get_timestamp() - self.time;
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
        let valid: Vec<Vec<u8>> = BufReader::new(&file)
            .split(b'\n')
            .map_while(Result::ok)
            .filter(|line| {
                !line.is_empty()
                    && compare(&line[..line.len().min(10)], timestamp_validity) != Ordering::Less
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
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.lock()?;
    let written = file.write_all(data);
    file.unlock()?;
    written
}

/// `new DeduplicationHandler(...)`'s options after the handler.
#[derive(Debug, Clone)]
pub struct DeduplicationOptions {
    /// `$deduplicationStore`: the store file; by default one in the
    /// system's temporary directory.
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
/// $deduplicationLevel, $time, $bubble)`.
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
        let store = options.store.unwrap_or_else(default_store);
        let dedup = Deduplication {
            store,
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

    /// `flush()`.
    pub fn flush(&self) -> Result<(), Thrown> {
        self.0.flush()
    }

    /// `clear()`.
    pub fn clear(&self) {
        self.0.clear();
    }
}

/// `sys_get_temp_dir() . '/monolog-dedup-' . substr(md5(__FILE__), 0,
/// 20) . '.log'`, with this Rust file's path.
fn default_store() -> PathBuf {
    let mut hash = String::new();
    for byte in Md5::digest(file!().as_bytes()) {
        // Writing to a String cannot fail.
        let _ = write!(hash, "{byte:02x}");
    }
    env::temp_dir().join(format!("monolog-dedup-{}.log", &hash[..20]))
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
