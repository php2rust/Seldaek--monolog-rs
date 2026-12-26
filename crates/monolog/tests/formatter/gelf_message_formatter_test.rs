//! GelfMessageFormatterTest.php at monolog/monolog e371dd28. The
//! messages are the `php2rs-graylog2-gelf-php` crate's port of graylog2/gelf-php 2
//! (not the legacy 1.x API).
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/GelfMessageFormatterTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, json, ops};
use php2rs_graylog2_gelf_php::{Message, MessageInterface};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::formatter::{FormatterInterface, GelfMessage, GelfMessageFormatter};

use crate::support::{Record, array, epoch};

/// `getRecord(Level::Error, $message, channel: 'meh', context: ...,
/// datetime: @0, extra: ...)`.
fn record(
    message: &'static str,
    context: PhpArray,
    extra: PhpArray,
) -> php2rs_seldaek_monolog::LogRecord {
    Record {
        level: Level::Error,
        message,
        channel: "meh",
        context,
        datetime: Some(epoch()),
        extra,
    }
    .build()
}

/// `$formatter->format($record)`, which must be a `Gelf\Message`.
fn format(formatter: &GelfMessageFormatter, record: &php2rs_seldaek_monolog::LogRecord) -> Message {
    let formatted = formatter.format(record).unwrap();
    GelfMessage::of(&formatted).unwrap().0.clone()
}

#[test]
fn testDefaultFormatter() {
    let formatter = GelfMessageFormatter::default();
    let record = record("log", PhpArray::new(), PhpArray::new());

    let message = format(&formatter, &record);
    let default = (
        message.get_timestamp(),
        message
            .get_short_message()
            .map(|text| text.to_string_lossy().into_owned()),
        message.get_additional("facility").unwrap(),
        message.has_additional("line"),
        message.has_additional("file"),
        message.get_level().unwrap(),
        !message.get_host().is_empty(),
    );

    let formatter = GelfMessageFormatter::new(Some("mysystem"), None, "ctxt_", None);
    let message = format(&formatter, &record);

    assert_eq!(
        (
            (
                0.0,
                Some("log".to_owned()),
                Value::from("meh"),
                false,
                false,
                "error",
                true
            ),
            "mysystem".to_owned()
        ),
        (default, message.get_host())
    );
}

#[test]
fn testFormatWithFileAndLine() {
    let formatter = GelfMessageFormatter::default();
    let mut extra = array([("file", "test".into()), ("line", 14_i64.into())]);
    extra.insert(0_i64, "foo".into());
    let record = record("log", array([("from", "logger".into())]), extra);

    let message = format(&formatter, &record);

    assert_eq!(
        (Value::from("test"), Value::Int(14)),
        (
            message.get_additional("file").unwrap(),
            message.get_additional("line").unwrap()
        )
    );
}

/// `$message->toArray()[$key]`.
fn get(message: &Message, key: &str) -> Option<Value> {
    message.to_array().unwrap().get(&Key::from(key)).cloned()
}

#[test]
fn testFormatWithContext() {
    let formatter = GelfMessageFormatter::default();
    let record = record(
        "log",
        array([
            ("from", "logger".into()),
            ("trueBool", true.into()),
            ("falseBool", false.into()),
        ]),
        array([("key", "pair".into())]),
    );
    let message = format(&formatter, &record);

    // Test with extraPrefix
    let prefixed = GelfMessageFormatter::new(None, None, "CTX", None);
    let prefixed = format(&prefixed, &record);

    assert_eq!(
        [
            Some(Value::from("logger")),
            Some(Value::Int(1)),
            Some(Value::Int(0)),
            Some(Value::from("logger")),
            Some(Value::Int(1)),
            Some(Value::Int(0)),
        ],
        [
            get(&message, "_ctxt_from"),
            get(&message, "_ctxt_trueBool"),
            get(&message, "_ctxt_falseBool"),
            get(&prefixed, "_CTXfrom"),
            get(&prefixed, "_CTXtrueBool"),
            get(&prefixed, "_CTXfalseBool"),
        ]
    );
}

#[test]
fn testFormatWithContextContainingException() {
    let formatter = GelfMessageFormatter::default();
    let mut trace = PhpArray::new();
    trace.push("/some/file/1.php:23".into()).unwrap();
    trace.push("/some/file/2.php:3".into()).unwrap();
    let exception = array([
        ("class", "\\Exception".into()),
        ("file", "/some/file/in/dir.php:56".into()),
        ("trace", Value::Array(trace)),
    ]);
    let record = record(
        "log",
        array([
            ("from", "logger".into()),
            ("exception", Value::Array(exception)),
        ]),
        PhpArray::new(),
    );

    let message = format(&formatter, &record);

    assert_eq!(
        (Value::from("/some/file/in/dir.php"), Value::from("56")),
        (
            message.get_additional("file").unwrap(),
            message.get_additional("line").unwrap()
        )
    );
}

#[test]
fn testFormatWithExtra() {
    let formatter = GelfMessageFormatter::default();
    let record = record(
        "log",
        array([("from", "logger".into())]),
        array([
            ("key", "pair".into()),
            ("trueBool", true.into()),
            ("falseBool", false.into()),
        ]),
    );
    let message = format(&formatter, &record);

    // Test with extraPrefix
    let prefixed = GelfMessageFormatter::new(None, Some("EXT"), "ctxt_", None);
    let prefixed = format(&prefixed, &record);

    assert_eq!(
        [
            Some(Value::from("pair")),
            Some(Value::Int(1)),
            Some(Value::Int(0)),
            Some(Value::from("pair")),
            Some(Value::Int(1)),
            Some(Value::Int(0)),
        ],
        [
            get(&message, "_key"),
            get(&message, "_trueBool"),
            get(&message, "_falseBool"),
            get(&prefixed, "_EXTkey"),
            get(&prefixed, "_EXTtrueBool"),
            get(&prefixed, "_EXTfalseBool"),
        ]
    );
}

/// 200 for padding + metadata, plus `strlen()` of the values of
/// `toArray()` other than `level` and `timestamp` (only the strings
/// when `strings_only`).
fn message_length(message: &Message, strings_only: bool) -> usize {
    let mut length = 200;
    for (key, value) in message.to_array().unwrap().iter() {
        if matches!(key, Key::Str(name) if name.as_bytes() == b"level" || name.as_bytes() == b"timestamp")
        {
            continue;
        }
        if strings_only && !matches!(value, Value::String(_)) {
            continue;
        }
        length += ops::to_string(value).unwrap().len();
    }
    length
}

#[test]
fn testFormatWithLargeData() {
    let formatter = GelfMessageFormatter::default();
    let record = record(
        "log",
        array([("exception", " ".repeat(32767).into())]),
        array([("key", " ".repeat(32767).into())]),
    );
    let message = format(&formatter, &record);

    // The message length is no longer than the maximum allowed length
    assert!(message_length(&message, true) <= 65792);
}

#[test]
fn testFormatWithUnlimitedLength() {
    let formatter =
        GelfMessageFormatter::new(Some("LONG_SYSTEM_NAME"), None, "ctxt_", Some(i64::MAX));
    let record = record(
        "log",
        array([("exception", " ".repeat(32767 * 2).into())]),
        array([("key", " ".repeat(32767 * 2).into())]),
    );
    let message = format(&formatter, &record);

    // The message should not be truncated
    assert!(message_length(&message, false) >= 131_289);
}

#[test]
fn testFormatWithLargeCyrillicData() {
    let formatter = GelfMessageFormatter::default();
    let message = "в".repeat(32767);
    let record = record(
        Box::leak(message.into_boxed_str()),
        array([("exception", "а".repeat(32767).into())]),
        array([("key", "б".repeat(32767).into())]),
    );
    let message = format(&formatter, &record);

    let message_string = json::encode(&Value::Array(message.to_array().unwrap()), 0, 512).unwrap();

    assert!(message_string.json.is_some());
}
