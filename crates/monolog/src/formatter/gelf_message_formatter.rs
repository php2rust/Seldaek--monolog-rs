//! `GelfMessageFormatter`: records as GELF messages.
//!
//! PHP makes a `Gelf\Message` of graylog2/gelf-php; here it is a
//! [`GelfMessage`]: a PHP object around the message of the
//! `php2rs-graylog2-gelf-php` crate, the port of that library.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/GelfMessageFormatter.php

use std::any::Any;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value, ops};
use php2rs_graylog2_gelf_php::{Message, MessageInterface};

use super::{FormatterInterface, NormalizerFormatter};
use crate::{Level, LogRecord, utils};

/// A `Gelf\Message` object: the formatted record.
#[derive(Debug, Clone, PartialEq)]
pub struct GelfMessage(pub Message);

impl GelfMessage {
    /// The message as a PHP value.
    pub fn object(self) -> Value {
        Value::new_object(self)
    }

    /// The message a PHP value holds, if it is one.
    pub fn of(value: &Value) -> Option<&Self> {
        match value {
            Value::Object(object) => object.downcast_ref::<Self>(),
            _ => None,
        }
    }
}

impl PhpObject for GelfMessage {
    fn class(&self) -> &'static str {
        "Gelf\\Message"
    }

    /// The public properties: a message has none.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case("Gelf\\Message")
            || class.eq_ignore_ascii_case("Gelf\\MessageInterface")
    }

    fn methods(&self) -> Vec<String> {
        vec!["toArray".to_owned()]
    }

    /// `toArray()`.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let _ = arguments;
        name.eq_ignore_ascii_case("toArray")
            .then(|| self.0.to_array().map(Value::Array))
    }
}

/// `GelfMessageFormatter`: records as GELF messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GelfMessageFormatter {
    normalizer: NormalizerFormatter,
    system_name: String,
    extra_prefix: String,
    context_prefix: String,
    max_length: i64,
}

impl Default for GelfMessageFormatter {
    fn default() -> Self {
        Self::new(None, None, "ctxt_", None)
    }
}

/// `getGraylog2Priority($level)`: Monolog levels as Graylog2 priorities.
const fn get_graylog2_priority(level: Level) -> i64 {
    match level {
        Level::Debug => 7,
        Level::Info => 6,
        Level::Notice => 5,
        Level::Warning => 4,
        Level::Error => 3,
        Level::Critical => 2,
        Level::Alert => 1,
        Level::Emergency => 0,
    }
}

/// `strlen()` as an int.
fn strlen(bytes: &[u8]) -> i64 {
    i64::try_from(bytes.len()).unwrap_or(i64::MAX)
}

impl GelfMessageFormatter {
    /// `GelfMessageFormatter::DEFAULT_MAX_LENGTH`.
    pub const DEFAULT_MAX_LENGTH: i64 = 32766;

    /// `new GelfMessageFormatter($systemName, $extraPrefix,
    /// $contextPrefix, $maxLength)`: no or an empty system name is the
    /// host name.
    pub fn new(
        system_name: Option<&str>,
        extra_prefix: Option<&str>,
        context_prefix: &str,
        max_length: Option<i64>,
    ) -> Self {
        Self {
            normalizer: NormalizerFormatter::new(Some("U.u")),
            system_name: match system_name {
                None | Some("") => gethostname::gethostname().to_string_lossy().into_owned(),
                Some(name) => name.to_owned(),
            },
            extra_prefix: extra_prefix.unwrap_or_default().to_owned(),
            context_prefix: context_prefix.to_owned(),
            max_length: max_length.unwrap_or(Self::DEFAULT_MAX_LENGTH),
        }
    }

    /// The normalizer settings (`NormalizerFormatter`'s methods).
    pub const fn normalizer_mut(&mut self) -> &mut NormalizerFormatter {
        &mut self.normalizer
    }

    /// `Utils::substr($text, 0, $this->maxLength)`.
    fn cut(&self, text: &[u8]) -> PhpString {
        let length = usize::try_from(self.max_length).unwrap_or(0);
        PhpString::new(utils::substr(text, 0, Some(length)).to_vec())
    }

    /// `format($record)`: the message.
    pub fn format_message(&self, record: &LogRecord) -> Result<Message, Thrown> {
        let normalize = |fields: &PhpArray| -> Result<PhpArray, Thrown> {
            if fields.is_empty() {
                return Ok(PhpArray::new());
            }
            match self
                .normalizer
                .normalize_value(&Value::Array(fields.clone()))?
            {
                Value::Array(normalized) => Ok(normalized),
                _ => Ok(PhpArray::new()),
            }
        };
        let context = normalize(&record.context)?;
        let extra = normalize(&record.extra)?;

        let mut message = Message::new();
        message
            .set_timestamp(record.datetime.date())
            .set_short_message(Some(record.message.as_str().into()))
            .set_host(&self.system_name)
            .set_level(get_graylog2_priority(record.level))?;

        // message length + system name length + 200 for padding / metadata
        let len = 200 + strlen(record.message.as_bytes()) + strlen(self.system_name.as_bytes());

        if len > self.max_length {
            message.set_short_message(Some(self.cut(record.message.as_bytes())));
        }

        if !record.channel.is_empty() {
            message.set_additional("facility", record.channel.as_str().into())?;
        }

        self.set_additionals(&mut message, &extra, &self.extra_prefix)?;
        self.set_additionals(&mut message, &context, &self.context_prefix)?;

        if !message.has_additional("file")
            && let Some(Value::Array(exception)) = context.get(&Key::from("exception"))
            && let Some(file) = exception
                .get(&Key::from("file"))
                .filter(|file| !file.is_null())
        {
            let file = ops::to_string(file)?;
            let pattern = Pcre::new(b"/^(.+):([0-9]+)$/")
                .map_err(|error| Thrown::new("RuntimeException", error.to_string(), 0))?;
            let file = file.as_bytes();
            if let Ok(Some(matches)) = pattern.captures_from(file, 0)
                && let (Some(Some(path)), Some(Some(line))) = (matches.get(1), matches.get(2))
            {
                let group = |(start, end): (usize, usize)| {
                    Value::String(PhpString::new(file[start..end].to_vec()))
                };
                message.set_additional("file", group(*path))?;
                message.set_additional("line", group(*line))?;
            }
        }

        Ok(message)
    }

    /// The `foreach` over `$extra` or `$context`: keys with characters
    /// other than word characters, dots and dashes replaced by dashes,
    /// booleans as 1 or 0, arrays and objects as JSON, values cut at
    /// the maximum length.
    fn set_additionals(
        &self,
        message: &mut Message,
        fields: &PhpArray,
        prefix: &str,
    ) -> Result<(), Thrown> {
        for (key, val) in fields.iter() {
            let key: Vec<u8> = match key {
                Key::Int(index) => index.to_string().into_bytes(),
                Key::Str(name) => name
                    .as_bytes()
                    .iter()
                    .map(|&byte| {
                        if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-') {
                            byte
                        } else {
                            b'-'
                        }
                    })
                    .collect(),
            };
            let val = match val {
                Value::Bool(flag) => Value::Int((*flag).into()),
                other => other.clone(),
            };
            let val = match val {
                Value::Null
                | Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
                | Value::String(_) => val,
                other => Value::String(self.normalizer.to_json(&other, false)?.into()),
            };
            let name = [prefix.as_bytes(), &key].concat();
            let name = String::from_utf8_lossy(&name).into_owned();
            let text = ops::to_string(&val)?;
            let len = strlen(name.as_bytes()) + strlen(text.as_bytes());
            if len > self.max_length {
                message.set_additional(&name, Value::String(self.cut(text.as_bytes())))?;
                continue;
            }
            message.set_additional(&name, val)?;
        }
        Ok(())
    }
}

impl FormatterInterface for GelfMessageFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_message(record)
            .map(|message| GelfMessage(message).object())
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut formatted = PhpArray::new();
        for (index, record) in (0_i64..).zip(records) {
            formatted.insert(index, self.format(record)?);
        }
        Ok(Value::Array(formatted))
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
