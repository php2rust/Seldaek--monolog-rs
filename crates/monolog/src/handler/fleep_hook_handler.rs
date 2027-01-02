//! `FleepHookHandler`: posts records to a Fleep.io conversation webhook
//! over HTTPS, one connection per record.
//!
//! PHP throws `MissingExtensionException` without the openssl
//! extension; rustls is always there, so that error cannot happen.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/FleepHookHandler.php

use php2rs_compatibility_tools::value::{PhpArray, Thrown, url};

use super::abstract_processing_handler::AbstractProcessingHandler;
use super::socket::{SharedSocketTransport, StdTransport};
use super::socket_handler::socket_subclass;
use super::{AbstractHandler, SocketHandler, SocketHandlerOptions};
use crate::formatter::LineFormatter;
use crate::{LogRecord, SharedFormatter, shared};

/// `FleepHookHandler`: posts records to a Fleep.io conversation webhook over
/// HTTPS, one connection per record.
#[derive(Debug)]
pub struct FleepHookHandler {
    socket: SocketHandler,
    token: String,
}

impl FleepHookHandler {
    /// `FLEEP_HOST`.
    pub const FLEEP_HOST: &str = "fleep.io";
    /// `FLEEP_HOOK_URI`.
    pub const FLEEP_HOOK_URI: &str = "/hook/";

    /// `new FleepHookHandler($token, ...)`; `options` holds the
    /// `SocketHandler` arguments.
    pub fn new(token: &str, options: SocketHandlerOptions) -> Result<Self, Thrown> {
        Self::with_transport(token, options, shared(StdTransport))
    }

    /// [`Self::new`] with the transport that opens the socket.
    pub fn with_transport(
        token: &str,
        options: SocketHandlerOptions,
        transport: SharedSocketTransport,
    ) -> Result<Self, Thrown> {
        let connection_string = format!("ssl://{}:443", Self::FLEEP_HOST);
        Ok(Self {
            socket: SocketHandler::with_transport(&connection_string, options, transport)?,
            token: token.to_owned(),
        })
    }

    /// `buildHeader($content)`.
    fn build_header(&self, content: &[u8]) -> String {
        format!(
            "POST {}{} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n",
            Self::FLEEP_HOOK_URI,
            self.token,
            Self::FLEEP_HOST,
            content.len()
        )
    }
}

impl AbstractProcessingHandler for FleepHookHandler {
    fn base(&self) -> &AbstractHandler {
        self.socket.handler()
    }

    /// `getDefaultFormatter()`: a [`LineFormatter`] with inline line
    /// breaks that leaves out empty context and extra.
    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        let mut formatter = LineFormatter::new(None, None);
        formatter.allow_inline_line_breaks(true);
        formatter.ignore_empty_context_and_extra(true);
        Ok(shared(formatter))
    }

    /// `write($record)`: `generateDataStream()` (the header and
    /// `message=` with the formatted record), then `closeSocket()`.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let mut data_array = PhpArray::new();
        data_array.insert("message", record.formatted);
        let content = url::http_build_query(&data_array, b"&").unwrap_or_default();
        let mut data = self.build_header(&content).into_bytes();
        data.extend_from_slice(&content);
        self.socket.write_data(&data)?;
        self.socket.close_socket();
        Ok(())
    }
}

socket_subclass!(FleepHookHandler);
