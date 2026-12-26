//! `FlowdockFormatter`: records as Flowdock team inbox messages.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/FlowdockFormatter.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, ops};

use super::FormatterInterface;
use crate::LogRecord;

/// The longest subject message, in characters.
const MAX_LENGTH: usize = 45;

/// `FlowdockFormatter`: each record as the fields of a Flowdock message,
/// with the level, the channel and the extra values as tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowdockFormatter {
    source: String,
    source_email: String,
}

impl FlowdockFormatter {
    /// `new FlowdockFormatter($source, $sourceEmail)`.
    pub fn new(source: &str, source_email: &str) -> Self {
        Self {
            source: source.to_owned(),
            source_email: source_email.to_owned(),
        }
    }

    /// `format($record)`.
    pub fn format_message(&self, record: &LogRecord) -> Result<PhpArray, Thrown> {
        let mut tags = vec![
            Value::from("#logs"),
            format!("#{}", record.level.to_psr_log_level().as_str()).into(),
            format!("#{}", record.channel).into(),
        ];
        for value in record.extra.values() {
            let mut tag = b"#".to_vec();
            tag.extend_from_slice(ops::to_string(value)?.as_bytes());
            tags.push(Value::String(tag.into()));
        }
        let subject = format!(
            "in {}: {} - {}",
            self.source,
            record.level.get_name(),
            Self::get_short_message(&record.message)
        );
        let mut formatted = PhpArray::new();
        formatted.insert("source", self.source.as_str().into());
        formatted.insert("from_address", self.source_email.as_str().into());
        formatted.insert("subject", subject.into());
        formatted.insert("content", record.message.as_str().into());
        formatted.insert("tags", Value::Array(PhpArray::list(tags)));
        formatted.insert("project", self.source.as_str().into());
        Ok(formatted)
    }

    /// `getShortMessage($message)`: at most 45 characters, cut with
    /// ` ...`.
    pub fn get_short_message(message: &str) -> String {
        if message.chars().count() > MAX_LENGTH {
            let mut short: String = message.chars().take(MAX_LENGTH - 4).collect();
            short.push_str(" ...");
            return short;
        }
        message.to_owned()
    }
}

impl FormatterInterface for FlowdockFormatter {
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }

    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_message(record).map(Value::Array)
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut formatted = Vec::with_capacity(records.len());
        for record in records {
            formatted.push(Value::Array(self.format_message(record)?));
        }
        Ok(Value::Array(PhpArray::list(formatted)))
    }
}
