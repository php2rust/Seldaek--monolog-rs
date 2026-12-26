//! `StreamHandler`: writes records to a PHP stream (`php://memory`, a
//! file) or to the process's standard output or error.
//!
//! Streams are php2rs-compatibility-tools's ([`php2rs_compatibility_tools::value::stream`]); its warnings stand
//! for the errors PHP's handler catches with `set_error_handler()`.
//! `php://stdout`, `php://stderr` and `php://output` write to this
//! process's standard streams. Other wrappers (`http://`, `ftp://`, an
//! unknown scheme) cannot be opened: the error is PHP's for an unknown
//! wrapper.
//!
//! Not ported: `flock()` locking (`useLocking` is kept but has no
//! effect) and `stream_set_chunk_size()` (the chunk size is computed and
//! reported, as `getStreamChunkSize()` does, but streams here have no
//! chunks). `memory_limit` is an option, PHP's default `128M`.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/StreamHandler.php

use std::io::{self, Write};
use std::path::{MAIN_SEPARATOR, Path};
use std::sync::{Arc, Mutex};
use std::{fmt, fs};

use php2rs_compatibility_tools::value::stream::{self, Resource};
use php2rs_compatibility_tools::value::{Thrown, Value};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, utils};

/// `MAX_CHUNK_SIZE`.
const MAX_CHUNK_SIZE: i64 = 2_147_483_647;
/// `DEFAULT_CHUNK_SIZE`.
const DEFAULT_CHUNK_SIZE: i64 = 10 * 1024 * 1024;

/// The `$stream` argument: an open stream, or a URL or path to open on
/// the first write.
#[derive(Debug, Clone)]
pub enum Stream {
    /// A stream resource the caller opened (and closes).
    Resource(Resource),
    /// A URL or a file path; relative paths are from the current
    /// directory ([`utils::canonicalize_path`]).
    Url(String),
}

impl From<Resource> for Stream {
    fn from(resource: Resource) -> Self {
        Self::Resource(resource)
    }
}

impl From<&str> for Stream {
    fn from(url: &str) -> Self {
        Self::Url(url.to_owned())
    }
}

impl From<String> for Stream {
    fn from(url: String) -> Self {
        Self::Url(url)
    }
}

/// The other constructor arguments, with PHP's defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the PHP constructor's independent flags"
)]
pub struct StreamHandlerOptions {
    /// `$level`: [`Level::Debug`].
    pub level: LevelSpec,
    /// `$bubble`: true.
    pub bubble: bool,
    /// `$filePermission`: `chmod()` after a file is opened (Unix only).
    pub file_permission: Option<u32>,
    /// `$useLocking` (kept, not applied: see the module documentation).
    pub use_locking: bool,
    /// `$fileOpenMode`: `a`.
    pub file_open_mode: String,
    /// `ini_get('memory_limit')`, for the chunk size: `128M`.
    pub memory_limit: Option<String>,
}

impl Default for StreamHandlerOptions {
    fn default() -> Self {
        Self {
            level: LevelSpec::Level(Level::Debug),
            bubble: true,
            file_permission: None,
            use_locking: false,
            file_open_mode: "a".to_owned(),
            memory_limit: Some("128M".to_owned()),
        }
    }
}

/// `streamWrite($stream, $record)`, which a PHP subclass can override:
/// writes the formatted record to the stream, and gives the warning
/// message of a failed write (as `fwrite()` would raise it).
#[expect(
    clippy::disallowed_types,
    reason = "the handler keeps an overridden method that callers share"
)]
pub type StreamWrite = Arc<dyn Fn(&Resource, &LogRecord) -> Option<String> + Send + Sync>;

/// Where the handler writes.
#[derive(Debug, Clone)]
enum Sink {
    Resource(Resource),
    Stdout,
    Stderr,
}

#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the PHP handler's independent state flags"
)]
struct State {
    stream: Option<Sink>,
    error_message: Option<String>,
    dir_created: bool,
    retrying: bool,
    inode_url: Option<u64>,
}

/// Writes formatted records to a stream.
pub struct StreamHandler {
    base: AbstractHandler,
    /// `$url`; a subclass (`RotatingFileHandler`) changes it.
    url: Mutex<Option<String>>,
    stream_chunk_size: i64,
    file_permission: Option<u32>,
    use_locking: bool,
    file_open_mode: String,
    state: Mutex<State>,
    /// An overridden `streamWrite()`.
    stream_write: Mutex<Option<StreamWrite>>,
}

impl fmt::Debug for StreamHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamHandler")
            .field("base", &self.base)
            .field("url", &self.url)
            .field("stream_chunk_size", &self.stream_chunk_size)
            .field("file_permission", &self.file_permission)
            .field("use_locking", &self.use_locking)
            .field("file_open_mode", &self.file_open_mode)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl StreamHandler {
    /// `new StreamHandler($stream)` with the default options.
    pub fn new(stream: impl Into<Stream>) -> Result<Self, Thrown> {
        Self::with_options(Some(stream.into()), StreamHandlerOptions::default())
    }

    /// `new StreamHandler($stream, $level, $bubble, $filePermission,
    /// $useLocking, $fileOpenMode)`. A `None` stream is PHP's `null`,
    /// which fails on the first write.
    pub fn with_options(
        stream: Option<Stream>,
        options: StreamHandlerOptions,
    ) -> Result<Self, Thrown> {
        let base = AbstractHandler::new(options.level, options.bubble)?;
        let stream_chunk_size =
            match utils::expand_ini_shorthand_bytes(options.memory_limit.as_deref()) {
                Some(limit) if limit > 0 => MAX_CHUNK_SIZE.min((limit / 10).max(100 * 1024)),
                _ => DEFAULT_CHUNK_SIZE,
            };
        let (url, sink) = match stream {
            Some(Stream::Resource(resource)) => (None, Some(Sink::Resource(resource))),
            Some(Stream::Url(url)) => (Some(utils::canonicalize_path(&url)), None),
            None => (None, None),
        };
        Ok(Self {
            base,
            url: Mutex::new(url),
            stream_chunk_size,
            file_permission: options.file_permission,
            use_locking: options.use_locking,
            file_open_mode: options.file_open_mode,
            state: Mutex::new(State {
                stream: sink,
                ..State::default()
            }),
            stream_write: Mutex::new(None),
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `getStream()`: the open stream resource, if any. The standard
    /// streams have none.
    pub fn get_stream(&self) -> Option<Resource> {
        match &lock(&self.state).stream {
            Some(Sink::Resource(resource)) => Some(resource.clone()),
            _ => None,
        }
    }

    /// `getUrl()`.
    pub fn get_url(&self) -> Option<String> {
        lock(&self.url).clone()
    }

    /// `$this->url = $url`, for a subclass: the next write opens it.
    pub(crate) fn set_url(&self, url: Option<String>) {
        *lock(&self.url) = url;
    }

    /// `getStreamChunkSize()`.
    pub const fn get_stream_chunk_size(&self) -> i64 {
        self.stream_chunk_size
    }

    /// Whether `useLocking` was asked for.
    pub const fn uses_locking(&self) -> bool {
        self.use_locking
    }

    /// Overrides `streamWrite()` for writes to a stream resource, as a PHP
    /// subclass does; `None` restores the default.
    pub fn set_stream_write(&self, stream_write: Option<StreamWrite>) {
        *lock(&self.stream_write) = stream_write;
    }

    /// `close()`: closes a stream the handler opened from its URL; a
    /// stream the caller gave stays open.
    pub fn close(&self) -> Result<(), Thrown> {
        let stream = {
            let mut state = lock(&self.state);
            state.dir_created = false;
            state.stream.take()
        };
        if self.get_url().is_some()
            && let Some(Sink::Resource(resource)) = stream
            && resource.is_open()
        {
            stream::fclose(&resource)?;
        }
        Ok(())
    }

    /// `reset()`: the processors, then the stream of a URL (except
    /// `php://memory`) is closed.
    fn reset_handler(&self) {
        self.base.reset_processors();
        if self.get_url().is_some_and(|url| url != "php://memory") {
            // reset() cannot fail in PHP either: a close error is dropped
            // as `fclose()`'s warning would be.
            let _ = self.close();
        }
    }

    /// `write($record)`: the formatted record to the stream.
    pub(crate) fn write_record(&self, record: &LogRecord) -> Result<(), Thrown> {
        if self.has_url_inode_changed() {
            self.close()?;
            return self.write_record(record);
        }
        let sink = self.open(record)?;
        lock(&self.state).error_message = None;
        let custom = lock(&self.stream_write).clone();
        let error = match (custom, &sink) {
            (Some(write), Sink::Resource(resource)) => {
                write(resource, record).map(|warning| strip_function(&warning))
            }
            _ => stream_write(&sink, &bytes_of(&record.formatted)),
        };
        if let Some(error) = error {
            let retry = {
                let mut state = lock(&self.state);
                let retry =
                    !state.retrying && self.get_url().is_some_and(|url| url != "php://memory");
                if retry {
                    state.retrying = true;
                }
                retry
            };
            if retry {
                self.close()?;
                return self.write_record(record);
            }
            return Err(Thrown::new(
                "UnexpectedValueException",
                format!(
                    "Writing to the log file failed: {error}{}",
                    utils::get_record_message_for_exception(record)
                ),
                0,
            ));
        }
        lock(&self.state).retrying = false;
        Ok(())
    }

    /// The open stream, opened from the URL if needed.
    fn open(&self, record: &LogRecord) -> Result<Sink, Thrown> {
        if let Some(sink) = &lock(&self.state).stream
            && is_open(sink)
        {
            return Ok(sink.clone());
        }
        let url = self.get_url();
        let url = match url.as_deref() {
            None | Some("") => {
                return Err(Thrown::new(
                    "LogicException",
                    format!(
                        "Missing stream url, the stream can not be opened. This may be caused by a premature call to close().{}",
                        utils::get_record_message_for_exception(record)
                    ),
                    0,
                ));
            }
            Some(url) => url,
        };
        self.create_dir(url)?;
        let opened = match url.to_ascii_lowercase().as_str() {
            "php://stdout" | "php://output" => Ok(Sink::Stdout),
            "php://stderr" => Ok(Sink::Stderr),
            _ => self.fopen(url),
        };
        let sink = match opened {
            Ok(sink) => sink,
            Err(error) => {
                lock(&self.state).stream = None;
                return Err(Thrown::new(
                    "UnexpectedValueException",
                    format!(
                        "The stream or file \"{url}\" could not be opened in append mode: {error}{}",
                        utils::get_record_message_for_exception(record)
                    ),
                    0,
                ));
            }
        };
        let inode = self.inode_from_url();
        let mut state = lock(&self.state);
        state.stream = Some(sink.clone());
        state.inode_url = inode;
        drop(state);
        Ok(sink)
    }

    /// `fopen($url, $this->fileOpenMode)`, then `chmod()`: the stream,
    /// or the last error message.
    fn fopen(&self, url: &str) -> Result<Sink, String> {
        let _ = stream::take_warnings();
        let opened = stream::fopen(url.as_bytes(), self.file_open_mode.as_bytes());
        let warnings = stream::take_warnings();
        if let Some(permission) = self.file_permission {
            set_permission(url, permission);
        }
        match opened {
            Ok(Some(resource)) => Ok(Sink::Resource(resource)),
            Ok(None) => Err(warnings
                .last()
                .map_or_else(String::new, |warning| strip_function(warning))),
            // PHP's message for a wrapper it does not know.
            Err(_) => Err("Failed to open stream: No such file or directory".to_owned()),
        }
    }

    /// `createDir($url)`: the directory of a file URL, created once.
    fn create_dir(&self, url: &str) -> Result<(), Thrown> {
        if lock(&self.state).dir_created {
            return Ok(());
        }
        if let Some(dir) = dir_from_stream(url)
            && !Path::new(&dir).is_dir()
            && let Err(error) = fs::create_dir_all(&dir)
        {
            let message = io_message(&error);
            if !Path::new(&dir).is_dir() && !message.contains("File exists") {
                return Err(Thrown::new(
                    "UnexpectedValueException",
                    format!(
                        "There is no existing directory at \"{dir}\" and it could not be created: {message}"
                    ),
                    0,
                ));
            }
        }
        lock(&self.state).dir_created = true;
        Ok(())
    }

    /// `getInodeFromUrl()`.
    fn inode_from_url(&self) -> Option<u64> {
        let url = self.get_url()?;
        if url.starts_with("php://") {
            return None;
        }
        inode(url.strip_prefix("file://").unwrap_or(&url))
    }

    /// `hasUrlInodeWasChanged()`: the file was removed or replaced since
    /// it was opened, so it is opened again (once).
    fn has_url_inode_changed(&self) -> bool {
        let current = self.inode_from_url();
        let mut state = lock(&self.state);
        if state.inode_url.is_none() || state.retrying || state.inode_url == current {
            return false;
        }
        state.retrying = true;
        true
    }
}

impl Drop for StreamHandler {
    /// `Handler::__destruct()`: closes, and drops any error.
    fn drop(&mut self) {
        let _ = self.close();
    }
}

impl AbstractProcessingHandler for StreamHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        self.write_record(&record)
    }
}

processing_handler!(StreamHandler, reset = reset_handler);

fn is_open(sink: &Sink) -> bool {
    match sink {
        Sink::Resource(resource) => resource.is_open(),
        Sink::Stdout | Sink::Stderr => true,
    }
}

/// `(string) $record->formatted`.
fn bytes_of(formatted: &Value) -> Vec<u8> {
    formatted
        .to_php_string_or_stringable()
        .map_or_else(Vec::new, |string| string.as_bytes().to_vec())
}

/// `streamWrite($stream, $record)`: writes all of `data`; the last error
/// message, if a write failed.
fn stream_write(sink: &Sink, data: &[u8]) -> Option<String> {
    match sink {
        Sink::Stdout => io::stdout().write_all(data).err().map(|e| io_message(&e)),
        Sink::Stderr => io::stderr().write_all(data).err().map(|e| io_message(&e)),
        Sink::Resource(resource) => {
            let _ = stream::take_warnings();
            let mut written = 0;
            while written < data.len() {
                match stream::fwrite(resource, &data[written..]) {
                    Ok(Some(count)) if count > 0 => {
                        written += usize::try_from(count).unwrap_or(data.len());
                    }
                    Ok(_) => break,
                    Err(thrown) => {
                        return Some(thrown.message.to_string_lossy().into_owned());
                    }
                }
            }
            stream::take_warnings()
                .last()
                .map(|warning| strip_function(warning))
        }
    }
}

/// `preg_replace('{^(fopen|mkdir|fwrite)\(.*?\): }', '', $msg)`.
fn strip_function(message: &str) -> String {
    for function in ["fopen(", "mkdir(", "fwrite("] {
        if let Some(rest) = message.strip_prefix(function)
            && let Some(end) = rest.find("): ")
        {
            return rest[end + 3..].to_owned();
        }
    }
    message.to_owned()
}

/// `getDirFromStream($stream)`: the directory of a path or `file://`
/// URL; `None` for another scheme.
fn dir_from_stream(url: &str) -> Option<String> {
    let path = match url.find("://") {
        None => url,
        Some(_) => url.strip_prefix("file://")?,
    };
    Some(dirname(path))
}

/// `dirname($path)` for the paths a handler gets.
fn dirname(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind(['/', MAIN_SEPARATOR]) {
        Some(0) => "/".to_owned(),
        Some(index) => trimmed[..index].trim_end_matches('/').to_owned(),
        None => ".".to_owned(),
    }
}

/// PHP's text for an OS error (`strerror()`), without Rust's
/// `(os error N)` suffix.
fn io_message(error: &io::Error) -> String {
    let text = error.to_string();
    match text.find(" (os error") {
        Some(index) => text[..index].to_owned(),
        None => text,
    }
}

#[cfg(unix)]
fn set_permission(url: &str, permission: u32) {
    use std::os::unix::fs::PermissionsExt;
    let path = url.strip_prefix("file://").unwrap_or(url);
    // `@chmod()`: a failure is silent.
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(permission));
}

#[cfg(not(unix))]
fn set_permission(_: &str, _: u32) {}

#[cfg(unix)]
fn inode(path: &str) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(path).ok().map(|metadata| metadata.ino())
}

/// Windows has no inodes that PHP reads (`fileinode()` gives 0), so a
/// replaced file is never detected.
#[cfg(not(unix))]
fn inode(path: &str) -> Option<u64> {
    fs::metadata(path).ok().map(|_| 0)
}
