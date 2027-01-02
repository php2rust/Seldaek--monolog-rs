//! `CubeHandler`: sends records as events to a Cube server, over UDP or
//! HTTP.
//!
//! PHP checks that the sockets or curl extension is loaded. Here UDP goes
//! through [`std::net::UdpSocket`] and HTTP through a [`CurlClient`], so
//! there is nothing to check.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/CubeHandler.php
//!
//! [`CurlClient`]: super::curl::CurlClient

use std::net::UdpSocket;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, url};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::curl::{self, CurlRequest, SharedCurlClient, UreqClient};
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, shared, utils};

/// `$acceptedSchemes`.
const ACCEPTED_SCHEMES: [&str; 2] = ["http", "udp"];

/// `new CubeHandler($url, $level, $bubble)`: sends records as events to a Cube
/// server, over UDP or HTTP.
#[derive(Debug)]
pub struct CubeHandler {
    base: AbstractHandler,
    scheme: String,
    host: String,
    port: i64,
    udp_connection: Mutex<Option<UdpSocket>>,
    client: SharedCurlClient,
}

impl CubeHandler {
    /// `new CubeHandler($url)`: level `Debug`.
    pub fn new(url: &str) -> Result<Self, Thrown> {
        Self::with_level(url, Level::Debug, true)
    }

    /// `new CubeHandler($url, $level, $bubble)`: an `UnexpectedValueException`
    /// for a URL without a scheme, host or port, or with a scheme other
    /// than `http` and `udp`.
    pub fn with_level(
        url: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Self::with_client(url, level, bubble, shared(UreqClient::default()))
    }

    /// [`Self::with_level`] with the client that sends HTTP requests.
    pub fn with_client(
        url: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
        client: SharedCurlClient,
    ) -> Result<Self, Thrown> {
        let invalid = || {
            Thrown::new(
                "UnexpectedValueException",
                format!("URL \"{url}\" is not valid"),
                0,
            )
        };
        let url_info = url::parse_url(url.as_bytes()).ok_or_else(invalid)?;
        let (Some(scheme), Some(host), Some(port)) =
            (url_info.scheme, url_info.host, url_info.port)
        else {
            return Err(invalid());
        };
        let scheme = String::from_utf8_lossy(&scheme).into_owned();
        if !ACCEPTED_SCHEMES.contains(&scheme.as_str()) {
            return Err(Thrown::new(
                "UnexpectedValueException",
                format!(
                    "Invalid protocol ({scheme}). Valid options are {}",
                    ACCEPTED_SCHEMES.join(", ")
                ),
                0,
            ));
        }
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            scheme,
            host: String::from_utf8_lossy(&host).into_owned(),
            port,
            udp_connection: Mutex::new(None),
            client,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `connectUdp()`: a `LogicException` when no socket can be made or
    /// connected.
    fn connect_udp(&self) -> Result<UdpSocket, Thrown> {
        let socket = UdpSocket::bind(("0.0.0.0", 0))
            .map_err(|_| Thrown::new("LogicException", "Unable to create a socket", 0))?;
        let unable = || {
            Thrown::new(
                "LogicException",
                format!(
                    "Unable to connect to the socket at {}:{}",
                    self.host, self.port
                ),
                0,
            )
        };
        let port = u16::try_from(self.port).map_err(|_| unable())?;
        socket
            .connect((self.host.as_str(), port))
            .map_err(|_| unable())?;
        Ok(socket)
    }

    /// `writeUdp($data)`: a send error is dropped, as PHP drops
    /// `socket_send()`'s.
    fn write_udp(&self, data: &str) -> Result<(), Thrown> {
        let mut connection = lock(&self.udp_connection);
        if connection.is_none() {
            *connection = Some(self.connect_udp()?);
        }
        if let Some(socket) = connection.as_ref() {
            let _ = socket.send(data.as_bytes());
        }
        drop(connection);
        Ok(())
    }

    /// `writeHttp($data)`: the event in a JSON list.
    fn write_http(&self, data: &str) -> Result<(), Thrown> {
        let body = format!("[{data}]");
        let request = CurlRequest {
            url: format!("http://{}:{}/1.0/event/put", self.host, self.port),
            headers: vec![
                "Content-Type: application/json".to_owned(),
                format!("Content-Length: {}", body.len()),
            ],
            post_fields: body.into_bytes(),
        };
        curl::execute(self.client.as_ref(), &request, 5)?;
        Ok(())
    }

    /// `close()`: nothing to close.
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    const fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }
}

impl AbstractProcessingHandler for CubeHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    /// `write($record)`: `time`, `type` (the context's `type`, or the
    /// channel) and `data` (the rest of the context and the level).
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let mut data = PhpArray::new();
        data.insert("time", record.datetime.format("Y-m-d\\TH:i:s.uO").into());
        let mut context = record.context.clone();
        match context
            .get(&"type".into())
            .filter(|value| !value.is_null())
            .cloned()
        {
            Some(event_type) => {
                data.insert("type", event_type);
                context.remove(&"type".into());
            }
            None => data.insert("type", record.channel.as_str().into()),
        }
        context.insert("level", record.level.value().into());
        data.insert("data", Value::Array(context));

        let data = utils::json_encode(&Value::Array(data), None, false)?;
        if self.scheme == "http" {
            self.write_http(&data)
        } else {
            self.write_udp(&data)
        }
    }
}

processing_handler!(CubeHandler, reset = reset_handler);
