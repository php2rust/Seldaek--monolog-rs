//! `Monolog\Test\MonologTestCase`: records for tests, and an identity
//! formatter.
//!
//! Upstream: monolog/monolog src/Monolog/Test/MonologTestCase.php

use monolog::formatter::FormatterInterface;
use monolog::{JsonSerializableDateTimeImmutable, Level, LogRecord};
use php_value::{PhpArray, Thrown, Value};

/// `getRecord()`'s arguments, with its defaults.
pub struct Record {
    /// `$level`: `Level::Warning`.
    pub level: Level,
    /// `$message`: `test`.
    pub message: &'static str,
    /// `$context`: empty.
    pub context: PhpArray,
    /// `$channel`: `test`.
    pub channel: &'static str,
    /// `$datetime`: now, with microseconds.
    pub datetime: Option<JsonSerializableDateTimeImmutable>,
    /// `$extra`: empty.
    pub extra: PhpArray,
}

impl Default for Record {
    fn default() -> Self {
        Self {
            level: Level::Warning,
            message: "test",
            context: PhpArray::new(),
            channel: "test",
            datetime: None,
            extra: PhpArray::new(),
        }
    }
}

impl Record {
    /// `getRecord(...)`.
    pub fn build(self) -> LogRecord {
        LogRecord::new(
            self.datetime
                .unwrap_or_else(|| JsonSerializableDateTimeImmutable::new(true, None)),
            self.channel,
            self.level,
            self.message,
            self.context,
        )
        .with_extra(self.extra)
    }
}

/// `getRecord($level, $message)`.
pub fn get_record(level: Level, message: &'static str) -> LogRecord {
    Record {
        level,
        message,
        ..Record::default()
    }
    .build()
}

/// `getRecord()`.
pub fn record() -> LogRecord {
    Record::default().build()
}

/// `getIdentityFormatter()`: a record's message.
pub struct IdentityFormatter;

impl FormatterInterface for IdentityFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        Ok(record.message.as_str().into())
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        Ok(Value::Array(PhpArray::list(
            records.iter().map(|r| r.message.as_str().into()),
        )))
    }
}

/// A PHP array from pairs.
pub fn array<const N: usize>(pairs: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    array
}

/// A date in UTC, without microseconds when serialized, as a plain
/// `new \DateTimeImmutable('2022-02-22 00:00:00')` record date shows.
pub fn date(text: &str) -> JsonSerializableDateTimeImmutable {
    let zone = php_date::DateTimeZone::utc();
    JsonSerializableDateTimeImmutable::from_date(
        false,
        php_date::DateTimeImmutable::new(text, Some(&zone)).unwrap(),
    )
}

/// `date('Y-m-d')`.
pub fn today() -> String {
    php_date::DateTimeImmutable::now().format("Y-m-d")
}
