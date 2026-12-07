//! `ChromePHPFormatter`: records in the `ChromePHP` console format.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/ChromePHPFormatter.php

use php_value::{PhpArray, Thrown, Value, ops};

use super::FormatterInterface;
use crate::{Level, LogRecord};

/// `ChromePHPFormatter`: each record as `[channel, message, backtrace,
/// level]`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChromePHPFormatter;

impl ChromePHPFormatter {
    /// `toWildfireLevel($level)`: the `ChromePHP` name of the level.
    const fn to_wildfire_level(level: Level) -> &'static str {
        match level {
            Level::Debug => "log",
            Level::Info | Level::Notice => "info",
            Level::Warning => "warn",
            Level::Error | Level::Critical | Level::Alert | Level::Emergency => "error",
        }
    }

    /// `format($record)`. PHP also removes `file` and `line` from the
    /// caller's record; here the record does not change.
    pub fn format_entry(record: &LogRecord) -> Result<PhpArray, Thrown> {
        // Retrieve the line and file if set and remove them from the formatted extra
        let mut extra = record.extra.clone();
        let mut backtrace = Value::from("unknown");
        let file = extra.get(&"file".into()).filter(|v| !v.is_null()).cloned();
        let line = extra.get(&"line".into()).filter(|v| !v.is_null()).cloned();
        if let (Some(file), Some(line)) = (file, line) {
            let mut text = ops::to_string(&file)?.as_bytes().to_vec();
            text.extend_from_slice(b" : ");
            text.extend_from_slice(ops::to_string(&line)?.as_bytes());
            backtrace = Value::String(text.into());
            extra.remove(&"file".into());
            extra.remove(&"line".into());
        }
        let mut message = PhpArray::new();
        message.insert("message", record.message.as_str().into());
        if !record.context.is_empty() {
            message.insert("context", Value::Array(record.context.clone()));
        }
        if !extra.is_empty() {
            message.insert("extra", Value::Array(extra));
        }
        let message = if message.len() == 1 {
            record.message.as_str().into()
        } else {
            Value::Array(message)
        };
        Ok(PhpArray::list([
            record.channel.as_str().into(),
            message,
            backtrace,
            Self::to_wildfire_level(record.level).into(),
        ]))
    }
}

impl FormatterInterface for ChromePHPFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        Self::format_entry(record).map(Value::Array)
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut formatted = Vec::with_capacity(records.len());
        for record in records {
            formatted.push(Value::Array(Self::format_entry(record)?));
        }
        Ok(Value::Array(PhpArray::list(formatted)))
    }
}
