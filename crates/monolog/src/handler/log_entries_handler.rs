//! `LogEntriesHandler`: records to Logentries over a socket, each line
//! after the log token.
//!
//! PHP throws `MissingExtensionException` for SSL without the openssl
//! extension; rustls is always there, so that error cannot happen.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/LogEntriesHandler.php

use php2rs_compatibility_tools::value::{Thrown, ops};

use super::abstract_processing_handler::AbstractProcessingHandler;
use super::socket::{SharedSocketTransport, StdTransport};
use super::socket_handler::socket_subclass;
use super::{AbstractHandler, SocketHandler, SocketHandlerOptions};
use crate::{LogRecord, shared};

/// `LogEntriesHandler`: records to Logentries over a socket, each line after
/// the log token.
#[derive(Debug)]
pub struct LogEntriesHandler {
    socket: SocketHandler,
    log_token: String,
}

impl LogEntriesHandler {
    /// `$host`'s default.
    pub const DEFAULT_HOST: &str = "data.logentries.com";

    /// `new LogEntriesHandler($token, $useSSL, $level, $bubble, $host,
    /// ...)`; `options` holds the `SocketHandler` arguments.
    pub fn new(
        token: &str,
        use_ssl: bool,
        host: &str,
        options: SocketHandlerOptions,
    ) -> Result<Self, Thrown> {
        Self::with_transport(token, use_ssl, host, options, shared(StdTransport))
    }

    /// [`Self::new`] with the transport that opens the socket.
    pub fn with_transport(
        token: &str,
        use_ssl: bool,
        host: &str,
        options: SocketHandlerOptions,
        transport: SharedSocketTransport,
    ) -> Result<Self, Thrown> {
        let endpoint = if use_ssl {
            format!("ssl://{host}:443")
        } else {
            format!("{host}:80")
        };
        Ok(Self {
            socket: SocketHandler::with_transport(&endpoint, options, transport)?,
            log_token: token.to_owned(),
        })
    }
}

impl AbstractProcessingHandler for LogEntriesHandler {
    fn base(&self) -> &AbstractHandler {
        self.socket.handler()
    }

    /// `generateDataStream($record)`: the token, a space and the
    /// formatted record.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let mut data = format!("{} ", self.log_token).into_bytes();
        data.extend_from_slice(ops::to_string(&record.formatted)?.as_bytes());
        self.socket.write_data(&data)
    }
}

socket_subclass!(LogEntriesHandler);
