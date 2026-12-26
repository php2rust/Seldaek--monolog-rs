//! `LogRecord`: one log record.
//!
//! Upstream: monolog/monolog src/Monolog/LogRecord.php

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use crate::{JsonSerializableDateTimeImmutable, Level};

/// One log record.
///
/// `datetime`, `channel`, `level`, `message` and `context` are read-only
/// in PHP; `extra` and `formatted` may change. PHP gives each handler its
/// own copy (`clone`); here a record is a value, so a handler owns what
/// it gets.
#[derive(Debug, Clone, PartialEq)]
pub struct LogRecord {
    /// `$record->datetime`.
    pub datetime: JsonSerializableDateTimeImmutable,
    /// `$record->channel`.
    pub channel: String,
    /// `$record->level`.
    pub level: Level,
    /// `$record->message`.
    pub message: String,
    /// `$record->context`.
    pub context: PhpArray,
    /// `$record->extra`: processors add their data here.
    pub extra: PhpArray,
    /// `$record->formatted`: what the handler's formatter made of the
    /// record (`null` until then).
    pub formatted: Value,
}

impl LogRecord {
    /// `new LogRecord($datetime, $channel, $level, $message, $context)`,
    /// with no extra data and nothing formatted.
    pub fn new(
        datetime: JsonSerializableDateTimeImmutable,
        channel: impl Into<String>,
        level: Level,
        message: impl Into<String>,
        context: PhpArray,
    ) -> Self {
        Self {
            datetime,
            channel: channel.into(),
            level,
            message: message.into(),
            context,
            extra: PhpArray::new(),
            formatted: Value::Null,
        }
    }

    /// The same record with `extra` as its extra data.
    #[must_use]
    pub fn with_extra(mut self, extra: PhpArray) -> Self {
        self.extra = extra;
        self
    }

    /// `toArray()`: the record as the array that Monolog 2 used.
    pub fn to_array(&self) -> PhpArray {
        let mut array = PhpArray::new();
        array.insert("message", self.message.as_str().into());
        array.insert("context", self.context.clone().into());
        array.insert("level", self.level.value().into());
        array.insert("level_name", self.level.get_name().into());
        array.insert("channel", self.channel.as_str().into());
        array.insert("datetime", self.datetime.clone().object());
        array.insert("extra", self.extra.clone().into());
        array
    }

    /// `$record[$offset]` (`offsetGet()`): the Monolog 2 array keys. An
    /// unknown key is PHP's warning for an undefined property, and null.
    pub fn offset_get(&self, offset: &str) -> Value {
        match offset {
            "level_name" => self.level.get_name().into(),
            "level" => self.level.value().into(),
            "formatted" => self.formatted.clone(),
            _ => self
                .to_array()
                .get(&offset.into())
                .cloned()
                .unwrap_or_default(),
        }
    }

    /// `isset($record[$offset])` (`offsetExists()`).
    pub fn offset_exists(&self, offset: &str) -> bool {
        match offset {
            "level_name" | "level" | "message" | "context" | "channel" | "datetime" | "extra" => {
                true
            }
            "formatted" => !self.formatted.is_null(),
            _ => false,
        }
    }

    /// `$record[$offset] = $value` (`offsetSet()`): only `extra` (an
    /// array) and `formatted` may change.
    pub fn offset_set(&mut self, offset: &str, value: Value) -> Result<(), Thrown> {
        match offset {
            "extra" => match value {
                Value::Array(extra) => {
                    self.extra = extra;
                    Ok(())
                }
                _ => Err(Thrown::new(
                    "InvalidArgumentException",
                    "extra must be an array",
                    0,
                )),
            },
            "formatted" => {
                self.formatted = value;
                Ok(())
            }
            _ => Err(Thrown::new(
                "LogicException",
                format!("Unsupported operation: setting {offset}"),
                0,
            )),
        }
    }

    /// `unset($record[$offset])` (`offsetUnset()`): never allowed.
    #[expect(clippy::unused_self, reason = "the PHP method's signature")]
    pub fn offset_unset(&self, _offset: &str) -> Result<(), Thrown> {
        Err(Thrown::new("LogicException", "Unsupported operation", 0))
    }
}
