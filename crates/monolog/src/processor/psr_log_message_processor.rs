//! `PsrLogMessageProcessor`: replaces `{key}` placeholders in the message
//! with the context's values, as PSR-3 describes.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/PsrLogMessageProcessor.php

use php2rs_compatibility_tools::date::object;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};

use super::ProcessorInterface;
use crate::formatter::normalizer_formatter;
use crate::{JsonSerializableDateTimeImmutable, LogRecord, utils};

/// `new PsrLogMessageProcessor($dateFormat, $removeUsedContextFields)`:
/// replaces `{key}` placeholders in the message with the context's values, as
/// PSR-3 describes.
#[derive(Debug, Clone, Default)]
pub struct PsrLogMessageProcessor {
    date_format: Option<String>,
    remove_used_context_fields: bool,
}

impl PsrLogMessageProcessor {
    /// `SIMPLE_DATE`.
    pub const SIMPLE_DATE: &'static str = "Y-m-d\\TH:i:s.uP";

    /// `new PsrLogMessageProcessor($dateFormat, $removeUsedContextFields)`.
    pub fn new(date_format: Option<&str>, remove_used_context_fields: bool) -> Self {
        Self {
            date_format: date_format.map(str::to_owned),
            remove_used_context_fields,
        }
    }

    /// The text that replaces a placeholder for `value`.
    fn replacement(&self, value: &Value) -> Result<Vec<u8>, Thrown> {
        if let Value::Object(object) = value
            && let Some(date) = JsonSerializableDateTimeImmutable::of(value)
                .map(|date| date.date().clone())
                .or_else(|| object::date_of(value))
        {
            // Dates with a __toString use it when no format was asked for:
            // Monolog's follow the useMicroseconds flag that way.
            if self.date_format.is_none() {
                if let Some(date) = JsonSerializableDateTimeImmutable::of(value) {
                    return Ok(date.to_string().into_bytes());
                }
                if let Some(text) = normalizer_formatter::to_string(object.as_ref()) {
                    return Ok(text?.as_bytes().to_vec());
                }
            }
            let format = self.date_format.as_deref().unwrap_or(Self::SIMPLE_DATE);
            return Ok(date.format(format).into_bytes());
        }
        if !matches!(value, Value::Resource(_))
            && let Some(text) = value.to_php_string_or_stringable()
        {
            return Ok(text.as_bytes().to_vec());
        }
        Ok(match value {
            Value::Object(o) => {
                if let Some(case) = o.downcast_ref::<EnumCase>() {
                    let text = case.value().map_or_else(
                        || PhpString::from(case.name()),
                        |backing| backing.to_php_string().unwrap_or_default(),
                    );
                    return Ok(text.as_bytes().to_vec());
                }
                format!("[object {}]", utils::get_class(o.as_ref())).into_bytes()
            }
            Value::Array(_) => {
                let mut text = b"array".to_vec();
                text.extend_from_slice(utils::json_encode(value, None, true)?.as_bytes());
                text
            }
            other => format!("[{}]", gettype(other)).into_bytes(),
        })
    }
}

/// `gettype($value)` for what is left: resources.
fn gettype(value: &Value) -> &'static str {
    match value {
        Value::Resource(resource) if !resource.is_open() => "resource (closed)",
        Value::Resource(_) => "resource",
        Value::Null => "NULL",
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::Float(_) => "double",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

impl ProcessorInterface for PsrLogMessageProcessor {
    fn process(&self, record: LogRecord) -> Result<LogRecord, Thrown> {
        let message = record.message.as_bytes();
        if !message.contains(&b'{') {
            return Ok(record);
        }
        let mut replacements = Vec::new();
        let mut context = record.context.clone();
        for (key, value) in record.context.iter() {
            let mut placeholder = b"{".to_vec();
            placeholder.extend_from_slice(&key.bytes());
            placeholder.push(b'}');
            if !contains(message, &placeholder) {
                continue;
            }
            replacements.push((placeholder, self.replacement(value)?));
            if self.remove_used_context_fields {
                context.remove(key);
            }
        }
        let message = utils::strtr(message, &replacements);
        Ok(LogRecord {
            message: String::from_utf8_lossy(&message).into_owned(),
            context,
            ..record
        })
    }
}

/// `strpos($haystack, $needle) !== false`.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}
