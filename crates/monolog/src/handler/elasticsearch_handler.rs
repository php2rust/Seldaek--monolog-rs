//! `ElasticsearchHandler`: sends records to Elasticsearch with the bulk
//! API.
//!
//! PHP takes an elasticsearch-php client. Here the client is the
//! [`ElasticsearchClient`] trait; [`ElasticHttpClient`] sends the bulk
//! request over HTTP.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/ElasticsearchHandler.php

use std::any::Any;
use std::fmt;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::elastic_http::ElasticHttpClient;
use crate::formatter::ElasticsearchFormatter;
use crate::{LevelSpec, LogRecord, SharedFormatter, shared, utils};

/// The bulk API of an elasticsearch-php client.
pub trait ElasticsearchClient: Send + Sync {
    /// `$client->bulk(['body' => $body])`: the decoded response.
    fn bulk(&self, body: &[Value]) -> Result<Value, Thrown>;

    /// Whether the documents need a `_type`: true for a client before
    /// version 7 (elasticsearch-php's `Client::VERSION`).
    fn needs_type(&self) -> bool {
        false
    }
}

impl ElasticsearchClient for ElasticHttpClient {
    fn bulk(&self, body: &[Value]) -> Result<Value, Thrown> {
        Self::bulk(self, body)
    }
}

/// The `op_type` option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpType {
    /// `index`: adds or replaces a document.
    #[default]
    Index,
    /// `create`: adds a document only if it is not there.
    Create,
}

impl OpType {
    /// The option's value.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Index => "index",
            Self::Create => "create",
        }
    }
}

/// The handler options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElasticsearchOptions {
    /// `index`: the Elastic index name.
    pub index: String,
    /// `type`: the Elastic document type.
    pub kind: String,
    /// `ignore_error`: suppress Elasticsearch exceptions.
    pub ignore_error: bool,
    /// `op_type`: the Elastic `op_type` (index or create).
    pub op_type: OpType,
}

impl Default for ElasticsearchOptions {
    fn default() -> Self {
        Self {
            index: "monolog".to_owned(),
            kind: "_doc".to_owned(),
            ignore_error: false,
            op_type: OpType::Index,
        }
    }
}

/// `ElasticsearchHandler`: sends records to Elasticsearch with the bulk API.
pub struct ElasticsearchHandler {
    base: AbstractHandler,
    client: Box<dyn ElasticsearchClient>,
    options: ElasticsearchOptions,
    needs_type: bool,
}

impl fmt::Debug for ElasticsearchHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ElasticsearchHandler")
            .field("base", &self.base)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl ElasticsearchHandler {
    /// `new ElasticsearchHandler($client, $options, $level, $bubble)`.
    pub fn new(
        client: Box<dyn ElasticsearchClient>,
        mut options: ElasticsearchOptions,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        let base = AbstractHandler::new(level, bubble)?;
        let needs_type = client.needs_type();
        if !needs_type {
            // force the type to _doc for ES8/ES7
            "_doc".clone_into(&mut options.kind);
        }
        Ok(Self {
            base,
            client,
            options,
            needs_type,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `getOptions()`.
    pub const fn get_options(&self) -> &ElasticsearchOptions {
        &self.options
    }

    /// `bulkSend($records)`: uses the Elasticsearch bulk API to send a
    /// list of documents.
    fn bulk_send(&self, records: &[Value]) -> Result<(), Thrown> {
        match self.try_bulk_send(records) {
            Err(error) if !self.options.ignore_error => Err(Thrown::new(
                "RuntimeException",
                "Error sending messages to Elasticsearch",
                0,
            )
            .append_previous(error)),
            _ => Ok(()),
        }
    }

    /// The `try` block of `bulkSend()`.
    fn try_bulk_send(&self, records: &[Value]) -> Result<(), Thrown> {
        let mut body = Vec::with_capacity(records.len() * 2);
        for record in records {
            let empty = PhpArray::new();
            let fields = match record {
                Value::Array(record) => record,
                Value::Null => &empty,
                other => return Err(non_array_record(other)),
            };
            let mut target = PhpArray::new();
            target.insert("_index", field(fields, "_index"));
            if self.needs_type {
                target.insert("_type", field(fields, "_type"));
            }
            let mut action = PhpArray::new();
            action.insert(self.options.op_type.as_str(), Value::Array(target));
            body.push(Value::Array(action));
            let mut record = record.clone();
            if let Value::Array(record) = &mut record {
                record.remove(&Key::from("_index"));
                record.remove(&Key::from("_type"));
            }
            body.push(record);
        }
        let responses = self.client.bulk(&body)?;
        if responses_field(&responses, "errors") == Some(&Value::Bool(true)) {
            return Err(Self::create_exception_from_responses(&responses));
        }
        Ok(())
    }

    /// `createExceptionFromResponses($responses)`: only the first error
    /// is converted into an exception.
    fn create_exception_from_responses(responses: &Value) -> Thrown {
        if let Some(Value::Array(items)) = responses_field(responses, "items") {
            for item in items.values() {
                if let Some(Value::Array(error)) =
                    responses_field(item, "index").and_then(|index| responses_field(index, "error"))
                {
                    return Self::create_exception_from_error(error);
                }
            }
        }
        Thrown::new(
            ELASTIC_INVALID_ARGUMENT,
            "Elasticsearch failed to index one or more records.",
            0,
        )
    }

    /// `createExceptionFromError($error)`.
    fn create_exception_from_error(error: &PhpArray) -> Thrown {
        let previous = match error.get(&Key::from("caused_by")) {
            Some(Value::Array(caused_by)) => Some(Self::create_exception_from_error(caused_by)),
            _ => None,
        };
        let text = |name: &str| {
            error
                .get(&Key::from(name))
                .and_then(|value| ops::to_string(value).ok())
                .map_or_else(String::new, |text| {
                    String::from_utf8_lossy(text.as_bytes()).into_owned()
                })
        };
        let exception = Thrown::new(
            ELASTIC_INVALID_ARGUMENT,
            format!("{}: {}", text("type"), text("reason")),
            0,
        );
        match previous {
            Some(previous) => exception.append_previous(previous),
            None => exception,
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

/// `Elastic\Elasticsearch\Exception\InvalidArgumentException`.
const ELASTIC_INVALID_ARGUMENT: &str =
    "Elastic\\Elasticsearch\\Exception\\InvalidArgumentException";

/// What PHP throws when `bulkSend()` reads and unsets the keys of a
/// formatted record that is not an array.
fn non_array_record(record: &Value) -> Thrown {
    match record {
        Value::String(_) => Thrown::new(
            "TypeError",
            "Cannot access offset of type string on string",
            0,
        ),
        Value::Object(object) => Thrown::new(
            "Error",
            format!("Cannot use object of type {} as array", object.class()),
            0,
        ),
        _ => Thrown::new("Error", "Cannot unset offset in a non-array variable", 0),
    }
}

/// `$record[$name]`, `null` when it is not set.
fn field(record: &PhpArray, name: &str) -> Value {
    record.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

/// `$value[$name]` of an array.
fn responses_field<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    match value {
        Value::Array(array) => array.get(&Key::from(name)),
        _ => None,
    }
}

impl AbstractProcessingHandler for ElasticsearchHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(ElasticsearchFormatter::new(
            &self.options.index,
            &self.options.kind,
        )))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        self.bulk_send(&[record.formatted])
    }

    /// `setFormatter($formatter)`: only an [`ElasticsearchFormatter`],
    /// also inside wrapping formatters.
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        let unwrapped = utils::unwrap_formatter(&formatter);
        if !unwrapped
            .as_any()
            .is_some_and(<dyn Any>::is::<ElasticsearchFormatter>)
        {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "ElasticsearchHandler is only compatible with ElasticsearchFormatter",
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

processing_handler!(ElasticsearchHandler, reset = reset_handler);
