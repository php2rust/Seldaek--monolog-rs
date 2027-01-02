//! `LogmaticHandler`: records to Logmatic over a socket, as JSON after
//! the log token.
//!
//! PHP throws `MissingExtensionException` for SSL without the openssl
//! extension; rustls is always there, so that error cannot happen.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/LogmaticHandler.php

use php2rs_compatibility_tools::value::{Thrown, ops};

use super::abstract_processing_handler::AbstractProcessingHandler;
use super::socket::{SharedSocketTransport, StdTransport};
use super::socket_handler::socket_subclass;
use super::{AbstractHandler, SocketHandler, SocketHandlerOptions};
use crate::formatter::LogmaticFormatter;
use crate::{LogRecord, SharedFormatter, shared};

/// `LogmaticHandler`: records to Logmatic over a socket, as JSON after the log
/// token.
#[derive(Debug)]
pub struct LogmaticHandler {
    socket: SocketHandler,
    log_token: String,
    hostname: String,
    app_name: String,
}

impl LogmaticHandler {
    /// `new LogmaticHandler($token, $hostname, $appName, $useSSL, ...)`;
    /// `options` holds the `SocketHandler` arguments. An empty hostname
    /// or app name is not set on the formatter.
    pub fn new(
        token: &str,
        hostname: &str,
        app_name: &str,
        use_ssl: bool,
        options: SocketHandlerOptions,
    ) -> Result<Self, Thrown> {
        Self::with_transport(
            token,
            hostname,
            app_name,
            use_ssl,
            options,
            shared(StdTransport),
        )
    }

    /// [`Self::new`] with the transport that opens the socket.
    pub fn with_transport(
        token: &str,
        hostname: &str,
        app_name: &str,
        use_ssl: bool,
        options: SocketHandlerOptions,
        transport: SharedSocketTransport,
    ) -> Result<Self, Thrown> {
        let endpoint = if use_ssl {
            "ssl://api.logmatic.io:10515/v1/"
        } else {
            "api.logmatic.io:10514/v1/"
        };
        Ok(Self {
            socket: SocketHandler::with_transport(endpoint, options, transport)?,
            log_token: token.to_owned(),
            hostname: hostname.to_owned(),
            app_name: app_name.to_owned(),
        })
    }
}

impl AbstractProcessingHandler for LogmaticHandler {
    fn base(&self) -> &AbstractHandler {
        self.socket.handler()
    }

    /// `getDefaultFormatter()`: a [`LogmaticFormatter`] with the
    /// hostname and app name.
    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        let mut formatter = LogmaticFormatter::default();
        if !self.hostname.is_empty() {
            formatter.set_hostname(&self.hostname);
        }
        if !self.app_name.is_empty() {
            formatter.set_app_name(&self.app_name);
        }
        Ok(shared(formatter))
    }

    /// `generateDataStream($record)`: the token, a space and the
    /// formatted record.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let mut data = format!("{} ", self.log_token).into_bytes();
        data.extend_from_slice(ops::to_string(&record.formatted)?.as_bytes());
        self.socket.write_data(&data)
    }
}

socket_subclass!(LogmaticHandler);
