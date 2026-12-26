//! `GoogleCloudLoggingFormatter`: JSON for Google Cloud Logging.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/GoogleCloudLoggingFormatter.php

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::json_formatter::JsonRecord;
use super::json_subclass::json_subclass;
use super::{BatchMode, JsonFormatter};
use crate::LogRecord;

/// `DateTimeInterface::RFC3339_EXTENDED`.
const RFC3339_EXTENDED: &str = "Y-m-d\\TH:i:s.vP";

/// `GoogleCloudLoggingFormatter`: a `JsonFormatter` with the level name
/// as `severity` and the date as `time`, the structured logging fields of
/// Cloud Logging.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GoogleCloudLoggingFormatter {
    json: JsonFormatter,
}

impl GoogleCloudLoggingFormatter {
    /// `new GoogleCloudLoggingFormatter($batchMode, $appendNewline)`.
    pub fn new(batch_mode: BatchMode, append_newline: bool) -> Self {
        Self {
            json: JsonFormatter::new(batch_mode, append_newline),
        }
    }

    /// The `JsonFormatter` settings.
    pub const fn json_formatter(&self) -> &JsonFormatter {
        &self.json
    }

    /// The `JsonFormatter` settings, to change them.
    pub const fn json_formatter_mut(&mut self) -> &mut JsonFormatter {
        &mut self.json
    }
}

impl JsonRecord for GoogleCloudLoggingFormatter {
    fn json(&self) -> &JsonFormatter {
        &self.json
    }

    /// Adds `severity` and `time`, and removes `level`, `level_name` and
    /// `datetime`.
    fn normalize_json(&self, record: &LogRecord) -> Result<PhpArray, Thrown> {
        let mut normalized = self.json.normalize_json_record(record)?;
        let severity = normalized
            .get(&"level_name".into())
            .cloned()
            .unwrap_or(Value::Null);
        normalized.insert("severity", severity);
        normalized.insert("time", record.datetime.format(RFC3339_EXTENDED).into());
        for key in ["level", "level_name", "datetime"] {
            normalized.remove(&key.into());
        }
        Ok(normalized)
    }
}

json_subclass!(GoogleCloudLoggingFormatter);
