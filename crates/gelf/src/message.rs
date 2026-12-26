//! `Gelf\Message` and `Gelf\MessageInterface`: a GELF message.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Message.php src/Gelf/MessageInterface.php

use std::fmt;

use php2rs_compatibility_tools::date;
use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, numeric, ops};

/// The PSR-3 levels, by syslog level (0 to 7).
const PSR_LEVELS: [&str; 8] = [
    "emergency", // 0
    "alert",     // 1
    "critical",  // 2
    "error",     // 3
    "warning",   // 4
    "notice",    // 5
    "info",      // 6
    "debug",     // 7
];

/// What a GELF message gives: `MessageInterface`.
pub trait MessageInterface: fmt::Debug + Send + Sync {
    /// `getVersion()`: the GELF spec version.
    fn get_version(&self) -> String;

    /// `getHost()`: the host this message comes from.
    fn get_host(&self) -> String;

    /// `getShortMessage()`.
    fn get_short_message(&self) -> Option<PhpString>;

    /// `getFullMessage()`.
    fn get_full_message(&self) -> Option<PhpString>;

    /// `getTimestamp()`: seconds since the epoch.
    fn get_timestamp(&self) -> f64;

    /// `getLevel()`: the PSR-3 level.
    fn get_level(&self) -> Result<&'static str, Thrown>;

    /// `getSyslogLevel()`.
    fn get_syslog_level(&self) -> Result<i64, Thrown>;

    /// `getAdditional($key)`: an additional field; an unset one is a
    /// `RuntimeException`.
    fn get_additional(&self, key: &str) -> Result<Value, Thrown>;

    /// `hasAdditional($key)`.
    fn has_additional(&self, key: &str) -> bool;

    /// `getAllAdditionals()`.
    fn get_all_additionals(&self) -> PhpArray;

    /// `toArray()`: the message's fields.
    fn to_array(&self) -> Result<PhpArray, Thrown>;
}

/// A timestamp for [`Message::set_timestamp`]: `float|int|DateTimeInterface`.
#[derive(Debug, Clone, PartialEq)]
pub enum Timestamp {
    /// Seconds since the epoch.
    Float(f64),
    /// Whole seconds since the epoch.
    Int(i64),
    /// A date: `format("U.u")`.
    Date(DateTimeImmutable),
}

impl From<f64> for Timestamp {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<i64> for Timestamp {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<&DateTimeImmutable> for Timestamp {
    fn from(value: &DateTimeImmutable) -> Self {
        Self::Date(value.clone())
    }
}

/// `Message`: a GELF message, version 1.1 by default.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_field_names,
    reason = "the GELF fields `short_message` and `full_message`"
)]
pub struct Message {
    version: String,
    host: String,
    timestamp: f64,
    level: i64,
    short_message: Option<PhpString>,
    full_message: Option<PhpString>,
    additionals: PhpArray,
}

impl Default for Message {
    fn default() -> Self {
        Self::new()
    }
}

/// `RuntimeException`.
fn runtime_exception(message: String) -> Thrown {
    Thrown::new("RuntimeException", message, 0)
}

/// `$level` as `sprintf('%s')` writes it, `<null>` for null.
fn level_text(level: &Value) -> String {
    if matches!(level, Value::Null) {
        return "<null>".to_owned();
    }
    ops::to_string(level).map_or_else(
        |_| String::new(),
        |text| String::from_utf8_lossy(text.as_bytes()).into_owned(),
    )
}

/// `is_numeric($level)`.
fn is_numeric(level: &Value) -> bool {
    match level {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(text) => numeric::is_numeric(text.as_bytes()),
        _ => false,
    }
}

impl Message {
    /// `new Message()`: now, this host, level 1 (alert), version 1.1.
    pub fn new() -> Self {
        let (seconds, microseconds) = date::system_now();
        #[expect(clippy::cast_precision_loss, reason = "microtime(true) is a float")]
        let timestamp = seconds as f64 + f64::from(microseconds) / 1_000_000.0;
        Self {
            version: "1.1".to_owned(),
            host: gethostname::gethostname().to_string_lossy().into_owned(),
            timestamp,
            level: 1, //ALERT
            short_message: None,
            full_message: None,
            additionals: PhpArray::new(),
        }
    }

    /// `Message::logLevelToPsr($level)`: an int, a numeric string or a
    /// PSR-3 level name (in any case) as the PSR-3 level.
    pub fn log_level_to_psr(level: &Value) -> Result<&'static str, Thrown> {
        if is_numeric(level) {
            if let Some(name) = usize::try_from(ops::to_int(level))
                .ok()
                .and_then(|index| PSR_LEVELS.get(index))
            {
                return Ok(name);
            }
        } else if let Value::String(text) = level {
            let lower = text.as_bytes().to_ascii_lowercase();
            if let Some(name) = PSR_LEVELS.iter().find(|name| name.as_bytes() == lower) {
                return Ok(name);
            }
        }
        Err(runtime_exception(format!(
            "Cannot convert log-level '{}' to psr-style",
            level_text(level)
        )))
    }

    /// `Message::logLevelToSyslog($level)`: the syslog level (0 to 7).
    pub fn log_level_to_syslog(level: &Value) -> Result<i64, Thrown> {
        if is_numeric(level) {
            let level = ops::to_int(level);
            if (0..8).contains(&level) {
                return Ok(level);
            }
        } else if let Value::String(text) = level {
            let lower = text.as_bytes().to_ascii_lowercase();
            if let Some(index) = PSR_LEVELS.iter().position(|name| name.as_bytes() == lower) {
                return Ok(i64::try_from(index).unwrap_or_default());
            }
        }
        Err(runtime_exception(format!(
            "Cannot convert log-level '{}' to syslog-style",
            level_text(level)
        )))
    }

    /// `setVersion($version)`.
    pub fn set_version(&mut self, version: &str) -> &mut Self {
        version.clone_into(&mut self.version);
        self
    }

    /// `setHost($host)`.
    pub fn set_host(&mut self, host: &str) -> &mut Self {
        host.clone_into(&mut self.host);
        self
    }

    /// `setShortMessage($shortMessage)`.
    pub fn set_short_message(&mut self, short_message: Option<PhpString>) -> &mut Self {
        self.short_message = short_message;
        self
    }

    /// `setFullMessage($fullMessage)`.
    pub fn set_full_message(&mut self, full_message: Option<PhpString>) -> &mut Self {
        self.full_message = full_message;
        self
    }

    /// `setTimestamp($timestamp)`: a date is read as `format("U.u")`.
    pub fn set_timestamp(&mut self, timestamp: impl Into<Timestamp>) -> &mut Self {
        self.timestamp = match timestamp.into() {
            Timestamp::Float(seconds) => seconds,
            #[expect(clippy::cast_precision_loss, reason = "(float) $timestamp")]
            Timestamp::Int(seconds) => seconds as f64,
            Timestamp::Date(date) => ops::to_float(&Value::string(date.format("U.u"))),
        };
        self
    }

    /// `setLevel($level)`: an int, a numeric string or a PSR-3 level.
    pub fn set_level(&mut self, level: impl Into<Value>) -> Result<&mut Self, Thrown> {
        self.level = Self::log_level_to_syslog(&level.into())?;
        Ok(self)
    }

    /// `setAdditional($key, $value)`: an empty key is a
    /// `RuntimeException`.
    pub fn set_additional(&mut self, key: &str, value: Value) -> Result<&mut Self, Thrown> {
        if key.is_empty() {
            return Err(runtime_exception(
                "Additional field key cannot be empty".to_owned(),
            ));
        }
        self.additionals.insert(key, value);
        Ok(self)
    }

    /// `isset($this->additionals[$key])`.
    fn additional(&self, key: &str) -> Option<&Value> {
        self.additionals
            .get(&Key::from(key))
            .filter(|value| !matches!(value, Value::Null))
    }
}

impl MessageInterface for Message {
    fn get_version(&self) -> String {
        self.version.clone()
    }

    fn get_host(&self) -> String {
        self.host.clone()
    }

    fn get_short_message(&self) -> Option<PhpString> {
        self.short_message.clone()
    }

    fn get_full_message(&self) -> Option<PhpString> {
        self.full_message.clone()
    }

    fn get_timestamp(&self) -> f64 {
        self.timestamp
    }

    fn get_level(&self) -> Result<&'static str, Thrown> {
        Self::log_level_to_psr(&Value::Int(self.level))
    }

    fn get_syslog_level(&self) -> Result<i64, Thrown> {
        Self::log_level_to_syslog(&Value::Int(self.level))
    }

    fn get_additional(&self, key: &str) -> Result<Value, Thrown> {
        self.additional(key)
            .cloned()
            .ok_or_else(|| runtime_exception(format!("Additional key '{key}' is not defined")))
    }

    fn has_additional(&self, key: &str) -> bool {
        self.additional(key).is_some()
    }

    fn get_all_additionals(&self) -> PhpArray {
        self.additionals.clone()
    }

    /// The fields, then the additional fields with a `_` prefix; empty
    /// strings, nulls and other empty values are left out, booleans and
    /// ints kept.
    fn to_array(&self) -> Result<PhpArray, Thrown> {
        let optional = |text: &Option<PhpString>| text.clone().map_or(Value::Null, Value::String);
        let mut message = PhpArray::new();
        message.insert("version", self.get_version().into());
        message.insert("host", self.get_host().into());
        message.insert("short_message", optional(&self.short_message));
        message.insert("full_message", optional(&self.full_message));
        message.insert("level", self.get_syslog_level()?.into());
        message.insert("timestamp", self.get_timestamp().into());

        // add additionals
        for (key, value) in self.additionals.iter() {
            let key = match key {
                Key::Int(index) => format!("_{index}").into_bytes(),
                Key::Str(name) => [b"_".as_slice(), name.as_bytes()].concat(),
            };
            message.insert(PhpString::new(key), value.clone());
        }

        // return after filtering empty strings and null values
        let mut filtered = PhpArray::new();
        for (key, value) in message.iter() {
            let keep = match value {
                Value::Bool(_) | Value::Int(_) => true,
                Value::String(text) => !text.is_empty(),
                other => other.is_truthy(),
            };
            if keep {
                filtered.insert(key.clone(), value.clone());
            }
        }
        Ok(filtered)
    }
}
