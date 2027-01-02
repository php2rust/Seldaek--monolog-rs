//! `ElasticaHandler`: sends records to Elasticsearch as Elastica
//! documents.
//!
//! PHP takes a ruflin/elastica `Client`. Here the client is the
//! [`ElasticaClient`] trait; [`ElasticHttpClient`] adds the documents
//! with the bulk API, as Elastica does.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/ElasticaHandler.php

use std::any::Any;
use std::fmt;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::elastic_http::ElasticHttpClient;
use crate::formatter::{ElasticaDocument, ElasticaFormatter};
use crate::{LevelSpec, LogRecord, SharedFormatter, shared, utils};

/// `Elastica\Client::addDocuments()`.
pub trait ElasticaClient: Send + Sync {
    /// `$client->addDocuments($documents)`. The errors are Elastica's
    /// `ExceptionInterface` or a `TransportException`.
    fn add_documents(&self, documents: &[Value]) -> Result<(), Thrown>;
}

impl ElasticaClient for ElasticHttpClient {
    /// One bulk request with an `index` action for each document. A
    /// value that is not an [`ElasticaDocument`] is a `TypeError`, as
    /// Elastica's typed parameters give one; a failed action is an
    /// `Elastica\Exception\Bulk\ResponseException`.
    fn add_documents(&self, documents: &[Value]) -> Result<(), Thrown> {
        let mut body = Vec::with_capacity(documents.len() * 2);
        for document in documents {
            let Some(document) = ElasticaDocument::of(document) else {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "Elastica\\Client::addDocuments(): each document must be of type Elastica\\Document, {} given",
                        document.debug_type()
                    ),
                    0,
                ));
            };
            let mut target = PhpArray::new();
            target.insert("_index", document.get_index().into());
            let mut action = PhpArray::new();
            action.insert("index", Value::Array(target));
            body.push(Value::Array(action));
            body.push(Value::Array(document.get_data().clone()));
        }
        let response = self.bulk(&body)?;
        let Value::Array(response) = response else {
            return Ok(());
        };
        if response.get(&Key::from("errors")) != Some(&Value::Bool(true)) {
            return Ok(());
        }
        Err(Thrown::new(
            "Elastica\\Exception\\Bulk\\ResponseException",
            format!(
                "Error in one or more bulk request actions:\n\n{}",
                action_errors(&response)
            ),
            0,
        ))
    }
}

/// The errors of the failed actions, one per line: `type: reason`.
fn action_errors(response: &PhpArray) -> String {
    let mut errors = String::new();
    let Some(Value::Array(items)) = response.get(&Key::from("items")) else {
        return errors;
    };
    for item in items.values() {
        let Value::Array(item) = item else { continue };
        for action in item.values() {
            let Value::Array(action) = action else {
                continue;
            };
            let Some(Value::Array(error)) = action.get(&Key::from("error")) else {
                continue;
            };
            let text = |name: &str| match error.get(&Key::from(name)) {
                Some(Value::String(text)) => String::from_utf8_lossy(text.as_bytes()).into_owned(),
                _ => String::new(),
            };
            errors.push_str(&text("type"));
            errors.push_str(": ");
            errors.push_str(&text("reason"));
            errors.push('\n');
        }
    }
    errors
}

/// The handler options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElasticaOptions {
    /// `index`: the Elastic index name.
    pub index: String,
    /// `type`: the Elastic document type (removed in Elastica 7).
    pub kind: String,
    /// `ignore_error`: suppress Elastica exceptions.
    pub ignore_error: bool,
}

impl Default for ElasticaOptions {
    fn default() -> Self {
        Self {
            index: "monolog".to_owned(),
            kind: "record".to_owned(),
            ignore_error: false,
        }
    }
}

/// `ElasticaHandler`: sends records to Elasticsearch as Elastica documents.
pub struct ElasticaHandler {
    base: AbstractHandler,
    client: Box<dyn ElasticaClient>,
    options: ElasticaOptions,
}

impl fmt::Debug for ElasticaHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ElasticaHandler")
            .field("base", &self.base)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl ElasticaHandler {
    /// `new ElasticaHandler($client, $options, $level, $bubble)`.
    pub fn new(
        client: Box<dyn ElasticaClient>,
        options: ElasticaOptions,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            client,
            options,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `getOptions()`.
    pub const fn get_options(&self) -> &ElasticaOptions {
        &self.options
    }

    /// `bulkSend($documents)`: uses the Elasticsearch bulk API to send a
    /// list of documents.
    fn bulk_send(&self, documents: &[Value]) -> Result<(), Thrown> {
        match self.client.add_documents(documents) {
            Err(error) if !self.options.ignore_error => Err(Thrown::new(
                "RuntimeException",
                "Error sending messages to Elasticsearch",
                0,
            )
            .append_previous(error)),
            _ => Ok(()),
        }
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

impl AbstractProcessingHandler for ElasticaHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(ElasticaFormatter::new(
            &self.options.index,
            Some(&self.options.kind),
        )))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        self.bulk_send(&[record.formatted])
    }

    /// `setFormatter($formatter)`: only an [`ElasticaFormatter`], also
    /// inside wrapping formatters.
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        let unwrapped = utils::unwrap_formatter(&formatter);
        if !unwrapped
            .as_any()
            .is_some_and(<dyn Any>::is::<ElasticaFormatter>)
        {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "ElasticaHandler is only compatible with ElasticaFormatter",
                0,
            ));
        }
        self.base.set_formatter(formatter);
        Ok(())
    }

    /// `handleBatch($records)`: all records in one bulk request.
    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        let documents = self.get_formatter()?.format_batch(&records)?;
        let documents: Vec<Value> = match documents {
            Value::Array(documents) => documents.values().cloned().collect(),
            other => vec![other],
        };
        self.bulk_send(&documents)
    }
}

processing_handler!(ElasticaHandler, reset = reset_handler);
