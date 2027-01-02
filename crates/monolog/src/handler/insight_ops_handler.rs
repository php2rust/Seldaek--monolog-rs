//! `InsightOpsHandler`: records to Rapid7 `InsightOps` over a socket, each
//! line after the log token.
//!
//! PHP throws `MissingExtensionException` for SSL without the openssl
//! extension; rustls is always there, so that error cannot happen.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/InsightOpsHandler.php

use php2rs_compatibility_tools::value::{Thrown, ops};

use super::abstract_processing_handler::AbstractProcessingHandler;
use super::socket::{SharedSocketTransport, StdTransport};
use super::socket_handler::socket_subclass;
use super::{AbstractHandler, SocketHandler, SocketHandlerOptions};
use crate::{LogRecord, shared};

/// `InsightOpsHandler`: records to Rapid7 `InsightOps` over a socket, each line
/// after the log token.
#[derive(Debug)]
pub struct InsightOpsHandler {
    socket: SocketHandler,
    log_token: String,
}

impl InsightOpsHandler {
    /// `new InsightOpsHandler($token, $region, $useSSL, $level, $bubble,
    /// ...)`; `options` holds the `SocketHandler` arguments. PHP's
    /// default region is `us`.
    pub fn new(
        token: &str,
        region: &str,
        use_ssl: bool,
        options: SocketHandlerOptions,
    ) -> Result<Self, Thrown> {
        Self::with_transport(token, region, use_ssl, options, shared(StdTransport))
    }

    /// [`Self::new`] with the transport that opens the socket.
    pub fn with_transport(
        token: &str,
        region: &str,
        use_ssl: bool,
        options: SocketHandlerOptions,
        transport: SharedSocketTransport,
    ) -> Result<Self, Thrown> {
        let endpoint = if use_ssl {
            format!("ssl://{region}.data.logs.insight.rapid7.com:443")
        } else {
            format!("{region}.data.logs.insight.rapid7.com:80")
        };
        Ok(Self {
            socket: SocketHandler::with_transport(&endpoint, options, transport)?,
            log_token: token.to_owned(),
        })
    }
}

impl AbstractProcessingHandler for InsightOpsHandler {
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

socket_subclass!(InsightOpsHandler);
