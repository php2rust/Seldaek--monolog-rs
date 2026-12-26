//! LogstashFormatterTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/LogstashFormatterTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_seldaek_monolog::formatter::LogstashFormatter;
use php2rs_seldaek_monolog::{Level, LogRecord};

use crate::support::{Record, array, epoch, get, json_decode};

fn format(formatter: &LogstashFormatter, record: &LogRecord) -> PhpArray {
    json_decode(&formatter.format_event(record).unwrap())
}

fn log_record(context: PhpArray, extra: PhpArray) -> LogRecord {
    Record {
        level: Level::Error,
        message: "log",
        channel: "meh",
        context,
        datetime: Some(epoch()),
        extra,
    }
    .build()
}

fn from_logger() -> PhpArray {
    array([("from", "logger".into())])
}

fn section(message: &PhpArray, key: &str, field: &str) -> Value {
    match get(message, key) {
        Value::Array(values) => get(&values, field),
        _ => Value::Null,
    }
}

#[test]
fn testDefaultFormatterV1() {
    let formatter = LogstashFormatter::new("test", Some("hostname"), "extra", "context");
    let record = log_record(PhpArray::new(), PhpArray::new());
    let message = format(&formatter, &record);
    assert_eq!(
        array([
            ("@timestamp", "1970-01-01T00:00:00.000000+00:00".into()),
            ("@version", 1_i64.into()),
            ("host", "hostname".into()),
            ("message", "log".into()),
            ("type", "test".into()),
            ("channel", "meh".into()),
            ("level", Level::Error.get_name().into()),
            ("monolog_level", Level::Error.value().into()),
        ]),
        message
    );
    let formatter = LogstashFormatter::new("mysystem", None, "extra", "context");
    let message = format(&formatter, &record);
    assert_eq!(Value::from("mysystem"), get(&message, "type"));
}

#[test]
fn testFormatWithFileAndLineV1() {
    let formatter = LogstashFormatter::new("test", None, "extra", "context");
    let record = log_record(
        from_logger(),
        array([("file", "test".into()), ("line", 14_i64.into())]),
    );
    let message = format(&formatter, &record);
    assert_eq!(
        (Value::from("test"), Value::from(14_i64)),
        (
            section(&message, "extra", "file"),
            section(&message, "extra", "line")
        )
    );
}

#[test]
fn testFormatWithContextV1() {
    let formatter = LogstashFormatter::new("test", None, "extra", "context");
    let record = log_record(from_logger(), array([("key", "pair".into())]));
    let message = format(&formatter, &record);
    assert_eq!(Value::from("logger"), section(&message, "context", "from"));

    // Test with extraPrefix
    let formatter = LogstashFormatter::new("test", None, "extra", "CTX");
    let message = format(&formatter, &record);
    assert_eq!(Value::from("logger"), section(&message, "CTX", "from"));
}

#[test]
fn testFormatWithExtraV1() {
    let formatter = LogstashFormatter::new("test", None, "extra", "context");
    let record = log_record(from_logger(), array([("key", "pair".into())]));
    let message = format(&formatter, &record);
    assert_eq!(Value::from("pair"), section(&message, "extra", "key"));

    // Test with extraPrefix
    let formatter = LogstashFormatter::new("test", None, "EXTRA", "context");
    let message = format(&formatter, &record);
    assert_eq!(Value::from("pair"), section(&message, "EXTRA", "key"));
}

#[test]
fn testFormatWithApplicationNameV1() {
    let formatter = LogstashFormatter::new("app", Some("test"), "extra", "context");
    let record = log_record(from_logger(), array([("key", "pair".into())]));
    let message = format(&formatter, &record);
    assert_eq!(Value::from("app"), get(&message, "type"));
}

#[test]
fn testFormatWithLatin9Data() {
    let formatter = LogstashFormatter::new("test", Some("hostname"), "extra", "context");
    let mut record = Record {
        level: Level::Error,
        message: "log",
        datetime: Some(epoch()),
        extra: array([(
            "user_agent",
            Value::String(PhpString::from(
                b"\xD6WN; FBCR/OrangeEspa\xF1a; Vers\xE3o/4.0; F\xE4rist".to_vec(),
            )),
        )]),
        ..Record::default()
    }
    .build();
    "¯\\_(ツ)_/¯".clone_into(&mut record.channel);
    let message = format(&formatter, &record);
    assert_eq!(
        (
            Value::from("1970-01-01T00:00:00.000000+00:00"),
            Value::from("log"),
            Value::from("¯\\_(ツ)_/¯"),
            Value::from("ERROR"),
            Value::from("test"),
            Value::from("hostname"),
            Value::from("\u{FFFD}WN; FBCR/OrangeEspa\u{FFFD}a; Vers\u{FFFD}o/4.0; F\u{FFFD}rist"),
        ),
        (
            get(&message, "@timestamp"),
            get(&message, "message"),
            get(&message, "channel"),
            get(&message, "level"),
            get(&message, "type"),
            get(&message, "host"),
            section(&message, "extra", "user_agent"),
        )
    );
}

#[test]
fn testRfc5424LevelOptInAddsSeverityWithoutRewritingMonologLevel() {
    let mut formatter = LogstashFormatter::new("test", Some("hostname"), "extra", "context");
    formatter.normalizer_mut().use_rfc5424_level(true);
    let message = format(&formatter, &log_record(PhpArray::new(), PhpArray::new()));
    assert_eq!(
        (
            Value::from(Level::Error.value()),
            Value::from(Level::Error.to_rfc5424_level())
        ),
        (
            get(&message, "monolog_level"),
            get(&message, "rfc5424_level")
        )
    );
}
