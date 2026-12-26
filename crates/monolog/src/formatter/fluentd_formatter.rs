//! `FluentdFormatter`: records in the Fluentd unix socket protocol.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/FluentdFormatter.php

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::FormatterInterface;
use crate::{LogRecord, utils};

/// `FluentdFormatter`: each record as `[tag, timestamp, message]` in
/// JSON. The tag is the channel, with the PSR-3 level when levels are in
/// the tag.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "PHP's two independent properties"
)]
pub struct FluentdFormatter {
    level_tag: bool,
    use_rfc5424_level: bool,
}

impl FluentdFormatter {
    /// `new FluentdFormatter($levelTag)`.
    pub const fn new(level_tag: bool) -> Self {
        Self {
            level_tag,
            use_rfc5424_level: false,
        }
    }

    /// `useRfc5424Level($use)`: writes the RFC 5424 severity (0 to 7) in
    /// `level` instead of Monolog's own value. Has no effect when the
    /// level is in the tag.
    pub const fn use_rfc5424_level(&mut self, enable: bool) -> &mut Self {
        self.use_rfc5424_level = enable;
        self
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
            let level = if self.use_rfc5424_level {
                record.level.to_rfc5424_level()
            } else {
                record.level.value()
            };
            message.insert("level", level.into());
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
