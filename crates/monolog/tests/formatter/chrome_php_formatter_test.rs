//! ChromePHPFormatterTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/ChromePHPFormatterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::formatter::{ChromePHPFormatter, FormatterInterface};
use php2rs_seldaek_monolog::{Level, LogRecord};

use crate::support::{Record, array, epoch};

fn log_record(level: Level, extra: PhpArray) -> LogRecord {
    Record {
        level,
        message: "log",
        channel: "meh",
        context: array([("from", "logger".into())]),
        datetime: Some(epoch()),
        extra,
    }
    .build()
}

fn entry(channel: &str, message: Value, backtrace: &str, level: &str) -> Value {
    Value::Array(PhpArray::list([
        channel.into(),
        message,
        backtrace.into(),
        level.into(),
    ]))
}

fn log_message() -> Value {
    Value::Array(array([
        ("message", "log".into()),
        ("context", Value::Array(array([("from", "logger".into())]))),
        ("extra", Value::Array(array([("ip", "127.0.0.1".into())]))),
    ]))
}

#[test]
fn testDefaultFormat() {
    let record = log_record(Level::Error, array([("ip", "127.0.0.1".into())]));
    assert_eq!(
        entry("meh", log_message(), "unknown", "error"),
        ChromePHPFormatter.format(&record).unwrap()
    );
}

#[test]
fn testFormatWithFileAndLine() {
    let record = log_record(
        Level::Critical,
        array([
            ("ip", "127.0.0.1".into()),
            ("file", "test".into()),
            ("line", 14_i64.into()),
        ]),
    );
    assert_eq!(
        entry("meh", log_message(), "test : 14", "error"),
        ChromePHPFormatter.format(&record).unwrap()
    );
}

fn plain_record(level: Level, message: &'static str, channel: &'static str) -> LogRecord {
    Record {
        level,
        message,
        channel,
        datetime: Some(epoch()),
        ..Record::default()
    }
    .build()
}

#[test]
fn testFormatWithoutContext() {
    let record = plain_record(Level::Debug, "log", "meh");
    assert_eq!(
        entry("meh", "log".into(), "unknown", "log"),
        ChromePHPFormatter.format(&record).unwrap()
    );
}

#[test]
fn testBatchFormatThrowException() {
    let records = [
        plain_record(Level::Info, "log", "meh"),
        plain_record(Level::Warning, "log2", "foo"),
    ];
    assert_eq!(
        Value::Array(PhpArray::list([
            entry("meh", "log".into(), "unknown", "info"),
            entry("foo", "log2".into(), "unknown", "warn"),
        ])),
        ChromePHPFormatter.format_batch(&records).unwrap()
    );
}
