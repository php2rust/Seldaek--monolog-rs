//! `CouchDBHandler`: posts each record as a JSON document to a `CouchDB`
//! database.
//!
//! PHP posts with `file_get_contents()` and an HTTP stream context;
//! here the request goes with `ureq`, with the same options: no
//! redirects, and an HTTP error status is not a failure.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/CouchDBHandler.php

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::value::{Thrown, ops};
use ureq::Agent;

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::formatter::{BatchMode, JsonFormatter};
use crate::{LevelSpec, LogRecord, SharedFormatter, shared};

/// The handler options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CouchDBOptions {
    /// `host`.
    pub host: String,
    /// `port`.
    pub port: u16,
    /// `dbname`.
    pub dbname: String,
    /// `username`.
    pub username: Option<String>,
    /// `password`.
    pub password: Option<String>,
}

impl Default for CouchDBOptions {
    fn default() -> Self {
        Self {
            host: "localhost".to_owned(),
            port: 5984,
            dbname: "logger".to_owned(),
            username: None,
            password: None,
        }
    }
}

/// `CouchDBHandler`: posts each record as a JSON document to a `CouchDB`
/// database.
#[derive(Debug)]
pub struct CouchDBHandler {
    base: AbstractHandler,
    options: CouchDBOptions,
    agent: Agent,
}

impl CouchDBHandler {
    /// `new CouchDBHandler($options, $level, $bubble)`.
    pub fn new(
        options: CouchDBOptions,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .build()
            .new_agent();
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            options,
            agent,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// The database URL, with the user name and password when both are
    /// set.
    fn url(&self) -> String {
        let basic_auth = match (&self.options.username, &self.options.password) {
            (Some(username), Some(password)) => format!("{username}:{password}@"),
            _ => String::new(),
        };
        format!(
            "http://{basic_auth}{}:{}/{}",
            self.options.host, self.options.port, self.options.dbname
        )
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

impl AbstractProcessingHandler for CouchDBHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(JsonFormatter::new(BatchMode::Json, false)))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let url = self.url();
        let content = ops::to_string(&record.formatted)?;
        let mut request = self
            .agent
            .post(&url)
            .header("Content-type", "application/json");
        if let (Some(username), Some(password)) = (&self.options.username, &self.options.password) {
            request = request.header(
                "Authorization",
                format!(
                    "Basic {}",
                    STANDARD.encode(format!("{username}:{password}"))
                ),
            );
        }
        let sent = request
            .send(content.as_bytes())
            .and_then(|mut response| response.body_mut().read_to_vec());
        if sent.is_err() {
            return Err(Thrown::new(
                "RuntimeException",
                format!("Could not connect to {url}"),
                0,
            ));
        }
        Ok(())
    }
}

processing_handler!(CouchDBHandler, reset = reset_handler);
