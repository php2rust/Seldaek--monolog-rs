//! `WildfireFormatter`: records in the Wildfire (`FirePHP`) message format.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/WildfireFormatter.php

use php2rs_compatibility_tools::value::json::JSON_UNESCAPED_UNICODE;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::FormatterInterface;
use super::normalizer_formatter::{self, Normalize, NormalizerFormatter};
use crate::throwable::ThrowableObject;
use crate::{Level, LogRecord};

/// `WildfireFormatter`: each record as `length|json|`, the JSON being
/// the console entry and the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WildfireFormatter {
    normalizer: NormalizerFormatter,
}

impl Default for WildfireFormatter {
    fn default() -> Self {
        Self::new(None)
    }
}

impl WildfireFormatter {
    /// `new WildfireFormatter($dateFormat)`.
    pub fn new(date_format: Option<&str>) -> Self {
        let mut normalizer = NormalizerFormatter::new(date_format);
        // http headers do not like non-ISO-8559-1 characters
        normalizer.remove_json_encode_option(JSON_UNESCAPED_UNICODE);
        Self { normalizer }
    }

    /// The normalizer settings (`NormalizerFormatter`'s methods).
    pub const fn normalizer_mut(&mut self) -> &mut NormalizerFormatter {
        &mut self.normalizer
    }

    /// `toWildfireLevel($level)`.
    const fn to_wildfire_level(level: Level) -> &'static str {
        match level {
            Level::Debug => "LOG",
            Level::Info | Level::Notice => "INFO",
            Level::Warning => "WARN",
            Level::Error | Level::Critical | Level::Alert | Level::Emergency => "ERROR",
        }
    }

    /// `format($record)` as a string. PHP also removes `file` and `line`
    /// from the caller's record; here the record does not change.
    pub fn format_message(&self, record: &LogRecord) -> Result<String, Thrown> {
        // Retrieve the line and file if set and remove them from the formatted extra
        let mut extra = record.extra.clone();
        let mut take = |key: &str| match extra.get(&key.into()) {
            Some(value) if !value.is_null() => {
                let value = value.clone();
                extra.remove(&key.into());
                value
            }
            _ => Value::from(""),
        };
        let file = take("file");
        let line = take("line");

        let mut message = PhpArray::new();
        message.insert("message", record.message.as_str().into());
        let handle_error = !record.context.is_empty() || !extra.is_empty();
        if !record.context.is_empty() {
            message.insert(
                "context",
                self.normalize(&Value::Array(record.context.clone()), 0)?,
            );
        }
        if !extra.is_empty() {
            message.insert("extra", self.normalize(&Value::Array(extra), 0)?);
        }
        let table = match message.get(&"context".into()) {
            Some(Value::Array(context)) => context
                .get(&"table".into())
                .filter(|v| !v.is_null())
                .cloned(),
            _ => None,
        };
        let message = if message.len() == 1 {
            record.message.as_str().into()
        } else {
            Value::Array(message)
        };
        let (kind, label, message) = table.map_or_else(
            || {
                (
                    Self::to_wildfire_level(record.level),
                    record.channel.clone(),
                    message,
                )
            },
            |table| {
                (
                    "TABLE",
                    format!("{}: {}", record.channel, record.message),
                    table,
                )
            },
        );

        // Create JSON object describing the appearance of the message in the console
        let mut entry = PhpArray::new();
        entry.insert("Type", kind.into());
        entry.insert("File", file);
        entry.insert("Line", line);
        entry.insert("Label", label.into());
        let json = self.normalizer.to_json(
            &Value::Array(PhpArray::list([Value::Array(entry), message])),
            handle_error,
        )?;

        // The message itself is a serialization of the above JSON object + it's length
        Ok(format!("{}|{json}|", json.len()))
    }
}

impl Normalize for WildfireFormatter {
    fn normalizer(&self) -> &NormalizerFormatter {
        &self.normalizer
    }

    /// Objects other than dates as they are.
    fn normalize(&self, data: &Value, depth: i64) -> Result<Value, Thrown> {
        if matches!(data, Value::Object(_)) && self.normalizer.format_date(data).is_none() {
            return Ok(data.clone());
        }
        normalizer_formatter::normalize(self, data, depth)
    }

    fn normalize_exception(&self, e: &ThrowableObject, depth: i64) -> Result<Value, Thrown> {
        normalizer_formatter::normalize_exception(self, e, depth).map(Value::Array)
    }
}

impl FormatterInterface for WildfireFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_message(record).map(Value::from)
    }

    fn format_batch(&self, _records: &[LogRecord]) -> Result<Value, Thrown> {
        Err(Thrown::new(
            "BadMethodCallException",
            "Batch formatting does not make sense for the WildfireFormatter",
            0,
        ))
    }
}
