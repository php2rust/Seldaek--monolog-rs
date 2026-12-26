//! `LogstashFormatter`: records in the Logstash event format.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/LogstashFormatter.php

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::{FormatterInterface, NormalizerFormatter};
use crate::LogRecord;

/// `LogstashFormatter`: one JSON Logstash event per record, with a
/// newline.
///
/// With `NormalizerFormatter::use_rfc5424_level()` the RFC 5424
/// severity is added as `rfc5424_level`; `level` stays the level name and
/// `monolog_level` its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogstashFormatter {
    normalizer: NormalizerFormatter,
    system_name: String,
    application_name: String,
    extra_key: String,
    context_key: String,
}

impl LogstashFormatter {
    /// `new LogstashFormatter($applicationName, $systemName, $extraKey,
    /// $contextKey)`. `None` as the system name is the host name;
    /// `$extraKey` and `$contextKey` are `extra` and `context` in PHP.
    pub fn new(
        application_name: &str,
        system_name: Option<&str>,
        extra_key: &str,
        context_key: &str,
    ) -> Self {
        Self {
            // Logstash takes an ISO 8601 date, with microseconds or not.
            normalizer: NormalizerFormatter::new(Some("Y-m-d\\TH:i:s.uP")),
            system_name: system_name.map_or_else(
                || gethostname::gethostname().to_string_lossy().into_owned(),
                str::to_owned,
            ),
            application_name: application_name.to_owned(),
            extra_key: extra_key.to_owned(),
            context_key: context_key.to_owned(),
        }
    }

    /// The normalizer settings (`NormalizerFormatter`'s methods).
    pub const fn normalizer_mut(&mut self) -> &mut NormalizerFormatter {
        &mut self.normalizer
    }

    /// `format($record)` as a string.
    pub fn format_event(&self, record: &LogRecord) -> Result<String, Thrown> {
        let record_data = self.normalizer.normalize_record(record)?;
        let field = |key: &str| record_data.get(&key.into()).cloned();
        let mut message = PhpArray::new();
        message.insert("@timestamp", field("datetime").unwrap_or(Value::Null));
        message.insert("@version", 1_i64.into());
        message.insert("host", self.system_name.as_str().into());
        if let Some(value) = field("message").filter(|v| !v.is_null()) {
            message.insert("message", value);
        }
        if let Some(value) = field("channel").filter(|v| !v.is_null()) {
            message.insert("type", value.clone());
            message.insert("channel", value);
        }
        if let Some(value) = field("level_name").filter(|v| !v.is_null()) {
            message.insert("level", value);
        }
        message.insert("monolog_level", record.level.value().into());
        if self.normalizer.uses_rfc5424_level() {
            message.insert("rfc5424_level", record.level.to_rfc5424_level().into());
        }
        if !self.application_name.is_empty() {
            message.insert("type", self.application_name.as_str().into());
        }
        for (section, key) in [("extra", &self.extra_key), ("context", &self.context_key)] {
            if let Some(Value::Array(values)) = field(section)
                && !values.is_empty()
            {
                message.insert(key.as_str(), Value::Array(values));
            }
        }
        let mut json = self.normalizer.to_json(&Value::Array(message), false)?;
        json.push('\n');
        Ok(json)
    }
}

impl FormatterInterface for LogstashFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_event(record).map(Value::from)
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut formatted = PhpArray::new();
        for (index, record) in (0_i64..).zip(records) {
            formatted.insert(index, self.format(record)?);
        }
        Ok(Value::Array(formatted))
    }
}
