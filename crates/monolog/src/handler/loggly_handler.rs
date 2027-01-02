//! `LogglyHandler`: sends records to Loggly, one by one or in bulk, with
//! optional tags.
//!
//! PHP keeps one curl handle per endpoint; here each request goes
//! through the [`CurlClient`].
//!
//! Upstream: monolog/monolog src/Monolog/Handler/LogglyHandler.php
//!
//! [`CurlClient`]: super::curl::CurlClient

use std::sync::Mutex;

use php2rs_compatibility_tools::value::{Thrown, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::curl::{self, CurlRequest, SharedCurlClient, UreqClient};
use crate::formatter::LogglyFormatter;
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, shared};

/// `HOST`.
const HOST: &str = "logs-01.loggly.com";
/// `ENDPOINT_SINGLE`.
const ENDPOINT_SINGLE: &str = "inputs";
/// `ENDPOINT_BATCH`.
const ENDPOINT_BATCH: &str = "bulk";

/// The `$tag` argument of `setTag()` and `addTag()`: a string or an
/// array of strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogglyTag {
    /// A string.
    One(String),
    /// An array of strings.
    Many(Vec<String>),
}

impl From<&str> for LogglyTag {
    fn from(tag: &str) -> Self {
        Self::One(tag.to_owned())
    }
}

impl From<Vec<String>> for LogglyTag {
    fn from(tags: Vec<String>) -> Self {
        Self::Many(tags)
    }
}

impl<const N: usize> From<[&str; N]> for LogglyTag {
    fn from(tags: [&str; N]) -> Self {
        Self::Many(tags.iter().map(|&tag| tag.to_owned()).collect())
    }
}

/// `new LogglyHandler($token, $level, $bubble)`: sends records to Loggly, one
/// by one or in bulk, with optional tags.
#[derive(Debug)]
pub struct LogglyHandler {
    base: AbstractHandler,
    token: String,
    tag: Mutex<Vec<String>>,
    client: SharedCurlClient,
}

impl LogglyHandler {
    /// `new LogglyHandler($token)`: level `Debug`.
    pub fn new(token: &str) -> Result<Self, Thrown> {
        Self::with_level(token, Level::Debug, true)
    }

    /// `new LogglyHandler($token, $level, $bubble)`.
    pub fn with_level(
        token: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Self::with_client(token, level, bubble, shared(UreqClient::default()))
    }

    /// [`Self::with_level`] with the client that sends the requests.
    pub fn with_client(
        token: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
        client: SharedCurlClient,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            token: token.to_owned(),
            tag: Mutex::new(Vec::new()),
            client,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `setTag($tag)`: no tags for `''` or `[]`.
    pub fn set_tag(&self, tag: impl Into<LogglyTag>) -> &Self {
        *lock(&self.tag) = match tag.into() {
            LogglyTag::One(tag) if tag.is_empty() => Vec::new(),
            LogglyTag::One(tag) => vec![tag],
            LogglyTag::Many(tags) => tags,
        };
        self
    }

    /// `addTag($tag)`: `array_unique(array_merge($this->tag, $tag))`; `''`
    /// adds nothing.
    pub fn add_tag(&self, tag: impl Into<LogglyTag>) -> &Self {
        let added = match tag.into() {
            LogglyTag::One(tag) if tag.is_empty() => return self,
            LogglyTag::One(tag) => vec![tag],
            LogglyTag::Many(tags) => tags,
        };
        let mut tags = lock(&self.tag);
        let merged: Vec<String> = tags.drain(..).chain(added).collect();
        for tag in merged {
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        drop(tags);
        self
    }

    /// The tags.
    pub fn get_tag(&self) -> Vec<String> {
        lock(&self.tag).clone()
    }

    /// `send($data, $endpoint)`.
    fn send(&self, data: Vec<u8>, endpoint: &str) -> Result<(), Thrown> {
        let mut headers = vec!["Content-Type: application/json".to_owned()];
        let tags = self.get_tag();
        if !tags.is_empty() {
            headers.push(format!("X-LOGGLY-TAG: {}", tags.join(",")));
        }
        let request = CurlRequest {
            url: format!("https://{HOST}/{endpoint}/{}/", self.token),
            headers,
            post_fields: data,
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

impl AbstractProcessingHandler for LogglyHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(LogglyFormatter::default()))
    }

    /// `handleBatch($records)`: the records at or above the level, without
    /// processors, formatted as one batch for the bulk endpoint.
    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        let level = self.base.get_level();
        let records: Vec<LogRecord> = records
            .into_iter()
            .filter(|record| record.level.value() >= level.value())
            .collect();
        if !records.is_empty() {
            let formatted = self.get_formatter()?.format_batch(&records)?;
            self.send(
                ops::to_string(&formatted)?.as_bytes().to_vec(),
                ENDPOINT_BATCH,
            )?;
        }
        Ok(())
    }

    /// `write($record)`: the formatted record to the single endpoint.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        self.send(
            ops::to_string(&record.formatted)?.as_bytes().to_vec(),
            ENDPOINT_SINGLE,
        )
    }
}

processing_handler!(LogglyHandler, reset = reset_handler);
