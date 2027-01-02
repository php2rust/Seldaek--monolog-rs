//! `FlowdockHandler`: posts records to a Flowdock team inbox over
//! HTTPS, one connection per record.
//!
//! PHP throws `MissingExtensionException` without the openssl
//! extension; rustls is always there, so that error cannot happen.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/FlowdockHandler.php

use std::any::Any;

use php2rs_compatibility_tools::value::Thrown;

use super::abstract_processing_handler::AbstractProcessingHandler;
use super::socket::{SharedSocketTransport, StdTransport};
use super::socket_handler::socket_subclass;
use super::{AbstractHandler, SocketHandler, SocketHandlerOptions};
use crate::formatter::FlowdockFormatter;
use crate::{LogRecord, SharedFormatter, shared, utils};

/// `FlowdockHandler`: posts records to a Flowdock team inbox over HTTPS, one
/// connection per record.
#[derive(Debug)]
pub struct FlowdockHandler {
    socket: SocketHandler,
    api_token: String,
}

impl FlowdockHandler {
    /// `new FlowdockHandler($apiToken, ...)`; `options` holds the
    /// `SocketHandler` arguments.
    pub fn new(api_token: &str, options: SocketHandlerOptions) -> Result<Self, Thrown> {
        Self::with_transport(api_token, options, shared(StdTransport))
    }

    /// [`Self::new`] with the transport that opens the socket.
    pub fn with_transport(
        api_token: &str,
        options: SocketHandlerOptions,
        transport: SharedSocketTransport,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            socket: SocketHandler::with_transport(
                "ssl://api.flowdock.com:443",
                options,
                transport,
            )?,
            api_token: api_token.to_owned(),
        })
    }

    /// `buildHeader($content)`.
    fn build_header(&self, content: &str) -> String {
        format!(
            "POST /v1/messages/team_inbox/{} HTTP/1.1\r\nHost: api.flowdock.com\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            self.api_token,
            content.len()
        )
    }
}

impl AbstractProcessingHandler for FlowdockHandler {
    fn base(&self) -> &AbstractHandler {
        self.socket.handler()
    }

    /// `setFormatter($formatter)`: only a [`FlowdockFormatter`], also
    /// inside wrapping formatters.
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        let unwrapped = utils::unwrap_formatter(&formatter);
        if !unwrapped
            .as_any()
            .is_some_and(<dyn Any>::is::<FlowdockFormatter>)
        {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "The FlowdockHandler requires an instance of Monolog\\Formatter\\FlowdockFormatter to function correctly",
                0,
            ));
        }
        self.socket.handler().set_formatter(formatter);
        Ok(())
    }

    /// `getDefaultFormatter()`: there is none.
    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Err(Thrown::new(
            "InvalidArgumentException",
            "The FlowdockHandler must be configured (via setFormatter) with an instance of Monolog\\Formatter\\FlowdockFormatter to function correctly",
            0,
        ))
    }

    /// `write($record)`: `generateDataStream()` (the header and the
    /// JSON of the formatted record), then `closeSocket()`.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let content = utils::json_encode(&record.formatted, None, false)?;
        let mut data = self.build_header(&content);
        data.push_str(&content);
        self.socket.write_data(data.as_bytes())?;
        self.socket.close_socket();
        Ok(())
    }
}

socket_subclass!(FlowdockHandler);
