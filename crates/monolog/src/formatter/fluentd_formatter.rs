//! `FluentdFormatter`: records in the Fluentd unix socket protocol.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/FluentdFormatter.php

use php_value::{PhpArray, Thrown, Value};

use super::FormatterInterface;
use crate::{LogRecord, utils};

/// `FluentdFormatter`: each record as `[tag, timestamp, message]` in
/// JSON. The tag is the channel, with the PSR-3 level when levels are in
/// the tag.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FluentdFormatter {
    level_tag: bool,
}

impl FluentdFormatter {
    /// `new FluentdFormatter($levelTag)`.
    pub const fn new(level_tag: bool) -> Self {
        Self { level_tag }
    }

    /// `isUsingLevelsInTag()`.
    pub const fn is_using_levels_in_tag(&self) -> bool {
        self.level_tag
    }

    /// `format($record)` as a string.
    pub fn format_message(&self, record: &LogRecord) -> Result<String, Thrown> {
        let mut tag = record.channel.clone();
        if self.level_tag {
            tag.push('.');
            tag.push_str(record.level.to_psr_log_level().as_str());
        }
        let mut message = PhpArray::new();
        message.insert("message", record.message.as_str().into());
        message.insert("context", Value::Array(record.context.clone()));
        message.insert("extra", Value::Array(record.extra.clone()));
        if !self.level_tag {
            message.insert("level", record.level.value().into());
            message.insert("level_name", record.level.get_name().into());
        }
        utils::json_encode(
            &Value::Array(PhpArray::list([
                tag.into(),
                record.datetime.date().get_timestamp().into(),
                Value::Array(message),
            ])),
            None,
            false,
        )
    }
}

impl FormatterInterface for FluentdFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_message(record).map(Value::from)
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut message = String::new();
        for record in records {
            message.push_str(&self.format_message(record)?);
        }
        Ok(message.into())
    }
}
