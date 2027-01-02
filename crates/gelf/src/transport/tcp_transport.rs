//! `Gelf\Transport\TcpTransport`: messages ended by a null byte on a
//! TCP (or SSL) connection.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Transport/TcpTransport.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::{PhpArray, Thrown};

use super::{
    AbstractTransport, SocketClient, SslOptions, StreamSocketClient, TransportInterface, lock,
};
use crate::MessageInterface;
use crate::encoder::{JsonEncoder, SharedEncoder, shared_encoder};

/// `DEFAULT_HOST`.
const DEFAULT_HOST: &str = "127.0.0.1";
/// `DEFAULT_PORT`.
const DEFAULT_PORT: i64 = 12201;
/// `AUTO_SSL_PORT`.
const AUTO_SSL_PORT: i64 = 12202;

/// `TcpTransport`: messages ended by a null byte on a TCP (or SSL) connection.
#[derive(Debug)]
pub struct TcpTransport {
    transport: AbstractTransport,
    host: String,
    port: i64,
    ssl_options: Option<SslOptions>,
    socket_client: Mutex<Box<dyn SocketClient>>,
}

impl Default for TcpTransport {
    fn default() -> Self {
        Self::new(DEFAULT_HOST, DEFAULT_PORT, None)
    }
}

impl TcpTransport {
    /// `new TcpTransport($host, $port, $sslOptions)`: port 12202 without
    /// SSL options uses the default ones.
    pub fn new(host: &str, port: i64, ssl_options: Option<SslOptions>) -> Self {
        let ssl_options = match ssl_options {
            None if port == AUTO_SSL_PORT => Some(SslOptions::default()),
            other => other,
        };
        let mut transport = Self {
            transport: AbstractTransport::new(shared_encoder(JsonEncoder)),
            host: host.to_owned(),
            port,
            ssl_options,
            socket_client: Mutex::new(Box::new(StreamSocketClient::new(
                "tcp",
                host,
                port,
                PhpArray::new(),
            ))),
        };
        transport.socket_client = Mutex::new(Box::new(StreamSocketClient::new(
            transport.get_scheme(),
            host,
            port,
            transport.get_context(),
        )));
        transport
    }

    /// The `host` property.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The `port` property.
    pub const fn port(&self) -> i64 {
        self.port
    }

    /// The `sslOptions` property.
    pub const fn ssl_options(&self) -> Option<&SslOptions> {
        self.ssl_options.as_ref()
    }

    /// Replaces the socket client, as PHPUnit's tests replace the
    /// `socketClient` property.
    pub fn set_socket_client(&self, socket_client: Box<dyn SocketClient>) {
        *lock(&self.socket_client) = socket_client;
    }

    /// `getScheme()`.
    const fn get_scheme(&self) -> &'static str {
        if self.ssl_options.is_none() {
            "tcp"
        } else {
            "ssl"
        }
    }

    /// `getContext()`: the SSL options as a stream context.
    pub fn get_context(&self) -> PhpArray {
        self.ssl_options
            .as_ref()
            .map_or_else(PhpArray::new, |options| {
                options.to_stream_context(Some(&self.host))
            })
    }

    /// `setConnectTimeout($timeout)`: in seconds. An error when the connection
    /// is already open.
    pub fn set_connect_timeout(&self, timeout: i64) -> Result<(), Thrown> {
        lock(&self.socket_client).set_connect_timeout(timeout)
    }

    /// `getConnectTimeout()`.
    pub fn get_connect_timeout(&self) -> i64 {
        lock(&self.socket_client).get_connect_timeout()
    }

    /// `setMessageEncoder($encoder)`: only an encoder whose output has
    /// no null byte; another is an `InvalidArgumentException`.
    pub fn set_message_encoder(&self, encoder: SharedEncoder) -> Result<&Self, Thrown> {
        if !encoder.is_no_null_byte() {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "TcpTransport only works with NoNullByteEncoderInterface encoders",
                0,
            ));
        }
        self.transport.set_message_encoder(encoder);
        Ok(self)
    }

    /// `getMessageEncoder()`.
    pub fn get_message_encoder(&self) -> SharedEncoder {
        self.transport.get_message_encoder()
    }
}

impl TransportInterface for TcpTransport {
    fn send(&self, message: &dyn MessageInterface) -> Result<usize, Thrown> {
        let mut raw_message = self.get_message_encoder().encode(message)?;
        raw_message.push(0);
        // send message in one packet
        lock(&self.socket_client).write(&raw_message)
    }
}
