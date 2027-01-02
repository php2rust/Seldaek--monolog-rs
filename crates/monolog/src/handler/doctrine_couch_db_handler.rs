//! `DoctrineCouchDBHandler`: posts each record to `CouchDB` with a
//! Doctrine `CouchDB` client.
//!
//! PHP takes doctrine/couchdb's `CouchDBClient`. Here the client is the
//! [`CouchDBClient`] trait; [`CouchDBHttpClient`] posts the document
//! over HTTP, as `CouchDBClient::postDocument()` does.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/DoctrineCouchDBHandler.php

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::value::{Key, Thrown, Value, json, ops};
use ureq::Agent;

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::formatter::NormalizerFormatter;
use crate::{LevelSpec, LogRecord, SharedFormatter, shared, utils};

/// `Doctrine\CouchDB\CouchDBClient::postDocument()`.
pub trait CouchDBClient: Send + Sync {
    /// `$client->postDocument($data)`.
    fn post_document(&self, data: &Value) -> Result<(), Thrown>;
}

/// Posts documents to one `CouchDB` database over HTTP, as
/// doctrine/couchdb's client with its socket HTTP client does.
#[derive(Debug, Clone)]
pub struct CouchDBHttpClient {
    agent: Agent,
    host: String,
    port: u16,
    database_name: String,
    /// `Basic base64(user:password)`.
    authorization: Option<String>,
}

impl CouchDBHttpClient {
    /// `CouchDBClient::create(['host' => $host, 'port' => $port,
    /// 'dbname' => $databaseName])`.
    pub fn new(host: &str, port: u16, database_name: &str) -> Self {
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .new_agent();
        Self {
            agent,
            host: host.to_owned(),
            port,
            database_name: database_name.to_owned(),
            authorization: None,
        }
    }

    /// The `user` and `password` options: basic authentication.
    #[must_use]
    pub fn with_credentials(mut self, user: &str, password: &str) -> Self {
        self.authorization = Some(format!(
            "Basic {}",
            STANDARD.encode(format!("{user}:{password}"))
        ));
        self
    }
}

impl CouchDBClient for CouchDBHttpClient {
    /// `POST /{database}` with the JSON document. A status other than
    /// 201 is `HTTPException::fromResponse()`; a failure to connect is
    /// `HTTPException::connectionFailure()` (with ureq's error text and
    /// errno 0).
    fn post_document(&self, data: &Value) -> Result<(), Thrown> {
        let path = format!("/{}", self.database_name);
        let body = utils::json_encode(data, Some(0), false)?;
        let mut request = self
            .agent
            .post(format!("http://{}:{}{path}", self.host, self.port))
            .header("Content-Type", "application/json");
        if let Some(authorization) = &self.authorization {
            request = request.header("Authorization", authorization);
        }
        let mut response = request.send(body.as_bytes()).map_err(|error| {
            Thrown::new(
                HTTP_EXCEPTION,
                format!(
                    "Could not connect to server at {}:{}: '0: {error}'",
                    self.host, self.port
                ),
                0,
            )
        })?;
        let status = response.status().as_u16();
        if status == 201 {
            return Ok(());
        }
        let body = response.body_mut().read_to_vec().unwrap_or_default();
        let body = json::decode_assoc(&body, 512, false).unwrap_or(Value::Null);
        let field = |name: &str| match &body {
            Value::Array(body) => body
                .get(&Key::from(name))
                .and_then(|value| ops::to_string(value).ok())
                .map_or_else(String::new, |text| {
                    String::from_utf8_lossy(text.as_bytes()).into_owned()
                }),
            _ => String::new(),
        };
        Err(Thrown::new(
            HTTP_EXCEPTION,
            format!(
                "HTTP Error with status {status} occurred while requesting {path}. Error: {} {}",
                field("error"),
                field("reason")
            ),
            status.into(),
        ))
    }
}

/// `Doctrine\CouchDB\HTTP\HTTPException`.
const HTTP_EXCEPTION: &str = "Doctrine\\CouchDB\\HTTP\\HTTPException";

/// `DoctrineCouchDBHandler`: posts each record to `CouchDB` with a Doctrine
/// `CouchDB` client.
pub struct DoctrineCouchDBHandler {
    base: AbstractHandler,
    client: Box<dyn CouchDBClient>,
}

impl fmt::Debug for DoctrineCouchDBHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DoctrineCouchDBHandler")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl DoctrineCouchDBHandler {
    /// `new DoctrineCouchDBHandler($client, $level, $bubble)`.
    pub fn new(
        client: Box<dyn CouchDBClient>,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            client,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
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

impl AbstractProcessingHandler for DoctrineCouchDBHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(NormalizerFormatter::default()))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        self.client.post_document(&record.formatted)
    }
}

processing_handler!(DoctrineCouchDBHandler, reset = reset_handler);
