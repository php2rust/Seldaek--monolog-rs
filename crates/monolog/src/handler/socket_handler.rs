//! `SocketHandler`: writes each formatted record to a socket, such as
//! `tcp://host:port`, `ssl://host:443` or `unix:///path`.
//!
//! PHP's protected `fsockopen()`, `pfsockopen()`, `streamSetTimeout()`,
//! `streamSetChunkSize()`, `fwrite()` and `streamGetMetadata()` are the
//! [`SocketTransport`] and [`SocketStream`] here, which a caller can
//! replace. `default_socket_timeout` is PHP's default, 60 seconds.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/SocketHandler.php

use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{Thrown, Value, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::socket::{SharedSocketTransport, SocketStream, StdTransport};
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, shared};

/// PHP's `default_socket_timeout` ini setting.
const DEFAULT_SOCKET_TIMEOUT: f64 = 60.0;

/// The constructor arguments after `$connectionString`, with PHP's
/// defaults.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "PHP's constructor takes $bubble and $persistent"
)]
pub struct SocketHandlerOptions {
    /// `$level`: debug.
    pub level: LevelSpec,
    /// `$bubble`: true.
    pub bubble: bool,
    /// `$persistent`: false.
    pub persistent: bool,
    /// `$timeout`: 0.
    pub timeout: f64,
    /// `$writingTimeout`: 10.
    pub writing_timeout: f64,
    /// `$connectionTimeout`: `default_socket_timeout` when `None`.
    pub connection_timeout: Option<f64>,
    /// `$chunkSize`: none.
    pub chunk_size: Option<usize>,
}

impl Default for SocketHandlerOptions {
    fn default() -> Self {
        Self {
            level: LevelSpec::Level(Level::Debug),
            bubble: true,
            persistent: false,
            timeout: 0.0,
            writing_timeout: 10.0,
            connection_timeout: None,
            chunk_size: None,
        }
    }
}

/// The settings and the connection, which PHP keeps in properties.
#[derive(Debug)]
struct State {
    connection_timeout: f64,
    timeout: f64,
    writing_timeout: f64,
    chunk_size: Option<usize>,
    persistent: bool,
    resource: Option<Box<dyn SocketStream>>,
    last_sent_bytes: Option<usize>,
    last_writing_at: Option<Instant>,
}

/// `SocketHandler`: writes each formatted record to a socket, such as
/// `tcp://host:port`, `ssl://host:443` or `unix:///path`.
#[derive(Debug)]
pub struct SocketHandler {
    base: AbstractHandler,
    connection_string: String,
    transport: SharedSocketTransport,
    state: Mutex<State>,
}

/// PHP's `"$float"` in a message.
fn float_text(value: f64) -> String {
    ops::to_string(&Value::Float(value)).map_or_else(|_| value.to_string(), |s| s.to_string())
}

/// `validateTimeout($value)`.
fn validate_timeout(value: f64) -> Result<(), Thrown> {
    if value < 0.0 {
        return Err(Thrown::new(
            "InvalidArgumentException",
            format!(
                "Timeout must be 0 or a positive float (got {})",
                float_text(value)
            ),
            0,
        ));
    }
    Ok(())
}

impl SocketHandler {
    /// `new SocketHandler($connectionString, ...)` on the standard
    /// library's sockets.
    pub fn new(connection_string: &str, options: SocketHandlerOptions) -> Result<Self, Thrown> {
        Self::with_transport(connection_string, options, shared(StdTransport))
    }

    /// `new SocketHandler(...)` that opens its connections with
    /// `transport` (PHP's subclasses and mocks replace `fsockopen()`).
    pub fn with_transport(
        connection_string: &str,
        options: SocketHandlerOptions,
        transport: SharedSocketTransport,
    ) -> Result<Self, Thrown> {
        let base = AbstractHandler::new(options.level, options.bubble)?;
        if let Some(timeout) = options.connection_timeout {
            validate_timeout(timeout)?;
        }
        validate_timeout(options.timeout)?;
        validate_timeout(options.writing_timeout)?;
        Ok(Self {
            base,
            connection_string: connection_string.to_owned(),
            transport,
            state: Mutex::new(State {
                connection_timeout: options.connection_timeout.unwrap_or(DEFAULT_SOCKET_TIMEOUT),
                timeout: options.timeout,
                writing_timeout: options.writing_timeout,
                chunk_size: options.chunk_size,
                persistent: options.persistent,
                resource: None,
                last_sent_bytes: None,
                last_writing_at: None,
            }),
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `close()`: closes the socket unless it is persistent.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "every handler's close() returns Result for the shared handler macro"
    )]
    pub fn close(&self) -> Result<(), Thrown> {
        if !self.is_persistent() {
            self.close_socket();
        }
        Ok(())
    }

    /// `closeSocket()`.
    pub fn close_socket(&self) {
        let resource = lock(&self.state).resource.take();
        drop(resource);
    }

    /// `setPersistent($persistent)`.
    pub fn set_persistent(&self, persistent: bool) -> &Self {
        lock(&self.state).persistent = persistent;
        self
    }

    /// `setConnectionTimeout($seconds)`.
    pub fn set_connection_timeout(&self, seconds: f64) -> Result<&Self, Thrown> {
        validate_timeout(seconds)?;
        lock(&self.state).connection_timeout = seconds;
        Ok(self)
    }

    /// `setTimeout($seconds)`.
    pub fn set_timeout(&self, seconds: f64) -> Result<&Self, Thrown> {
        validate_timeout(seconds)?;
        lock(&self.state).timeout = seconds;
        Ok(self)
    }

    /// `setWritingTimeout($seconds)`.
    pub fn set_writing_timeout(&self, seconds: f64) -> Result<&Self, Thrown> {
        validate_timeout(seconds)?;
        lock(&self.state).writing_timeout = seconds;
        Ok(self)
    }

    /// `setChunkSize($bytes)`.
    pub fn set_chunk_size(&self, bytes: usize) -> &Self {
        lock(&self.state).chunk_size = Some(bytes);
        self
    }

    /// `getConnectionString()`.
    pub fn get_connection_string(&self) -> &str {
        &self.connection_string
    }

    /// `isPersistent()`.
    pub fn is_persistent(&self) -> bool {
        lock(&self.state).persistent
    }

    /// `getConnectionTimeout()`.
    pub fn get_connection_timeout(&self) -> f64 {
        lock(&self.state).connection_timeout
    }

    /// `getTimeout()`.
    pub fn get_timeout(&self) -> f64 {
        lock(&self.state).timeout
    }

    /// `getWritingTimeout()`.
    pub fn get_writing_timeout(&self) -> f64 {
        lock(&self.state).writing_timeout
    }

    /// `getChunkSize()`.
    pub fn get_chunk_size(&self) -> Option<usize> {
        lock(&self.state).chunk_size
    }

    /// `fread($this->getResource(), $length)`, when there is a
    /// resource.
    pub(crate) fn read_resource(&self, length: usize) -> Vec<u8> {
        lock(&self.state)
            .resource
            .as_mut()
            .map_or_else(Vec::new, |resource| resource.read(length))
    }

    /// `isConnected()`: a resource that the other party has not closed.
    pub fn is_connected(&self) -> bool {
        Self::connected(&mut lock(&self.state))
    }

    fn connected(state: &mut State) -> bool {
        state
            .resource
            .as_mut()
            .is_some_and(|resource| !resource.eof())
    }

    /// `write($record)` with the data of `generateDataStream()`: connects
    /// if needed, then writes all of `data`. Subclasses call it with
    /// their own data.
    pub(crate) fn write_data(&self, data: &[u8]) -> Result<(), Thrown> {
        let mut state = lock(&self.state);
        if !Self::connected(&mut state) {
            self.connect(&mut state)?;
        }
        let written = Self::write_to_socket(&mut state, data);
        drop(state);
        written
    }

    /// `connect()`: `createSocketResource()`, `setSocketTimeout()` and
    /// `setStreamChunkSize()`.
    fn connect(&self, state: &mut State) -> Result<(), Thrown> {
        let mut resource = self
            .transport
            .open(
                &self.connection_string,
                state.persistent,
                state.connection_timeout,
            )
            .map_err(|error| {
                Thrown::new(
                    "UnexpectedValueException",
                    format!(
                        "Failed connecting to {} ({}: {})",
                        self.connection_string, error.errno, error.errstr
                    ),
                    0,
                )
            })?;
        let set_timeout = resource.set_timeout(Duration::from_secs_f64(state.timeout));
        // PHP keeps the resource before it sets the timeout
        state.resource = Some(resource);
        if !set_timeout {
            return Err(Thrown::new(
                "UnexpectedValueException",
                "Failed setting timeout with stream_set_timeout()",
                0,
            ));
        }
        if let Some(chunk_size) = state.chunk_size
            && let Some(resource) = state.resource.as_mut()
            && !resource.set_chunk_size(chunk_size)
        {
            return Err(Thrown::new(
                "UnexpectedValueException",
                "Failed setting chunk size with stream_set_chunk_size()",
                0,
            ));
        }
        Ok(())
    }

    /// `writeToSocket($data)`.
    fn write_to_socket(state: &mut State, data: &[u8]) -> Result<(), Thrown> {
        let length = data.len();
        let mut sent = 0;
        state.last_sent_bytes = Some(sent);
        state.last_writing_at = Some(Instant::now());
        while Self::connected(state) && sent < length {
            let Some(resource) = state.resource.as_mut() else {
                break;
            };
            // PHP leaves the stream's timed_out flag set after a write times
            // out, so a failed socket is closed and the next write reconnects
            let Some(chunk) = resource.write(&data[sent..]) else {
                state.resource = None;
                return Err(Thrown::new(
                    "RuntimeException",
                    "Could not write to socket",
                    0,
                ));
            };
            sent += chunk;
            if resource.timed_out() == Some(true) {
                state.resource = None;
                return Err(Thrown::new("RuntimeException", "Write timed-out", 0));
            }
            if Self::writing_is_timed_out(state, sent) {
                return Err(Thrown::new(
                    "RuntimeException",
                    format!(
                        "Write timed-out, no data sent for `{}` seconds, probably we got disconnected (sent {sent} of {length})",
                        float_text(state.writing_timeout)
                    ),
                    0,
                ));
            }
        }
        if !Self::connected(state) && sent < length {
            return Err(Thrown::new(
                "RuntimeException",
                format!(
                    "End-of-file reached, probably we got disconnected (sent {sent} of {length})"
                ),
                0,
            ));
        }
        Ok(())
    }

    /// `writingIsTimedOut($sent)`.
    fn writing_is_timed_out(state: &mut State, sent: usize) -> bool {
        if state.writing_timeout == 0.0 {
            return false;
        }
        if Some(sent) != state.last_sent_bytes {
            state.last_writing_at = Some(Instant::now());
            state.last_sent_bytes = Some(sent);
            return false;
        }
        thread::sleep(Duration::from_micros(100));
        let waited = state
            .last_writing_at
            .map_or(Duration::ZERO, |at| at.elapsed());
        if waited.as_secs_f64() >= state.writing_timeout {
            state.resource = None;
            return true;
        }
        false
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }
}

impl AbstractProcessingHandler for SocketHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    /// `write($record)` with `generateDataStream()`: the formatted
    /// record as a string.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let data = ops::to_string(&record.formatted)?;
        self.write_data(data.as_bytes())
    }
}

processing_handler!(SocketHandler, reset = reset_handler);

/// The methods a `SocketHandler` subclass inherits, for a type with a
/// `socket: SocketHandler` field: `handler()`, `socket()`, `close()`,
/// `reset()` and the handler interfaces. The type implements
/// [`AbstractProcessingHandler`] with its own `write()`
/// (`generateDataStream()`).
macro_rules! socket_subclass {
    ($type:ty) => {
        impl $type {
            /// The level, bubbling, processors and formatter.
            pub const fn handler(&self) -> &$crate::handler::AbstractHandler {
                self.socket.handler()
            }

            /// The inherited `SocketHandler` methods: timeouts,
            /// persistence, chunk size, connection string.
            pub const fn socket(&self) -> &$crate::handler::SocketHandler {
                &self.socket
            }

            /// `close()`.
            pub fn close(&self) -> Result<(), php2rs_compatibility_tools::value::Thrown> {
                self.socket.close()
            }

            fn reset_handler(&self) {
                self.socket.handler().reset_processors();
            }
        }

        $crate::handler::abstract_processing_handler::processing_handler!(
            $type,
            reset = reset_handler
        );
    };
}

pub(crate) use socket_subclass;
