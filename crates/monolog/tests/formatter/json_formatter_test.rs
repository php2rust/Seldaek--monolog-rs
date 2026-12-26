//! JsonFormatterTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's; PHP's `json_encode($record->toArray(),
//! JSON_FORCE_OBJECT)` is written out.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/JsonFormatterTest.php

use php2rs_compatibility_tools::value::object::{EnumCase, GenericObject, StringableObject};
use php2rs_compatibility_tools::value::{
    PhpArray, PhpObject, PhpString, Thrown, Value, ops, stream,
};
use php2rs_seldaek_monolog::formatter::{
    BatchMode, FormatterInterface, JsonFormatter, NormalizerFormatter,
};
use php2rs_seldaek_monolog::throwable::ThrowableObject;
use php2rs_seldaek_monolog::{Level, LogRecord, php_error};

use crate::support::{
    FailingToString, Record, array, date, get, get_record, incomplete_object, json_decode,
};

fn expected(record: &LogRecord) -> String {
    format!(
        "{{\"message\":\"{}\",\"context\":{{}},\"level\":{},\"level_name\":\"{}\",\"channel\":\"test\",\"datetime\":\"{}\",\"extra\":{{}}}}",
        record.message,
        record.level.value(),
        record.level.get_name(),
        record.datetime.format("Y-m-d\\TH:i:s.uP")
    )
}

#[test]
fn testConstruct() {
    let formatter = JsonFormatter::default();
    assert_eq!(
        (BatchMode::Json, true),
        (
            formatter.get_batch_mode(),
            formatter.is_appending_newlines()
        )
    );
    let formatter = JsonFormatter::new(BatchMode::Newlines, false);
    assert_eq!(
        (BatchMode::Newlines, false),
        (
            formatter.get_batch_mode(),
            formatter.is_appending_newlines()
        )
    );
}

#[test]
fn testFormat() {
    let record = Record::default().build();
    assert_eq!(
        format!("{}\n", expected(&record)),
        JsonFormatter::default().format_json(&record).unwrap()
    );
    let record = Record::default().build();
    assert_eq!(
        expected(&record),
        JsonFormatter::new(BatchMode::Json, false)
            .format_json(&record)
            .unwrap()
    );
}

#[test]
fn testFormatWithPrettyPrint() {
    let mut formatter = JsonFormatter::new(BatchMode::Json, false);
    formatter.normalizer_mut().set_json_pretty_print(true);
    let record = Record::default().build();
    assert_eq!(
        format!(
            "{{\n    \"message\": \"test\",\n    \"context\": {{}},\n    \"level\": 300,\n    \"level_name\": \"WARNING\",\n    \"channel\": \"test\",\n    \"datetime\": \"{}\",\n    \"extra\": {{}}\n}}",
            record.datetime.format("Y-m-d\\TH:i:s.uP")
        ),
        formatter.format_json(&record).unwrap()
    );
    formatter.normalizer_mut().set_json_pretty_print(false);
    let record = Record::default().build();
    assert_eq!(expected(&record), formatter.format_json(&record).unwrap());
}

#[test]
fn testFormatBatch() {
    let records = [
        Record::default().build(),
        Record {
            level: Level::Debug,
            ..Record::default()
        }
        .build(),
    ];
    let expected: Vec<String> = records.iter().map(expected).collect();
    assert_eq!(
        Value::from(format!("[{}]", expected.join(","))),
        JsonFormatter::default().format_batch(&records).unwrap()
    );
}

#[test]
fn testFormatBatchNewlines() {
    let records = [
        Record::default().build(),
        Record {
            level: Level::Debug,
            ..Record::default()
        }
        .build(),
    ];
    let expected: Vec<String> = records.iter().map(expected).collect();
    assert_eq!(
        Value::from(expected.join("\n")),
        JsonFormatter::new(BatchMode::Newlines, true)
            .format_batch(&records)
            .unwrap()
    );
}

fn format_with_exception(formatter: &JsonFormatter, e: ThrowableObject) -> String {
    formatter
        .format_json(
            &Record {
                level: Level::Critical,
                message: "foobar",
                channel: "core",
                context: array([("exception", e.object())]),
                datetime: Some(date("2022-02-22 00:00:00")),
                ..Record::default()
            }
            .build(),
        )
        .unwrap()
}

fn assert_context_contains_formatted_exception(expected: &str, actual: &str) {
    assert_eq!(
        format!(
            "{{\"message\":\"foobar\",\"context\":{{\"exception\":{expected}}},\"level\":500,\"level_name\":\"CRITICAL\",\"channel\":\"core\",\"datetime\":\"2022-02-22T00:00:00+00:00\",\"extra\":{{}}}}\n"
        ),
        actual
    );
}

fn formatted(class: &str, message: &str, line: u32, previous: Option<&str>) -> String {
    format!(
        "{{\"class\":\"{class}\",\"message\":\"{message}\",\"code\":0,\"file\":\"{}:{line}{}}}",
        file!(),
        previous.map_or_else(|| "\"".to_owned(), |p| format!("\",\"previous\":{p}"))
    )
}

#[test]
fn testDefFormatWithException() {
    let line = line!() + 1;
    let e = ThrowableObject::new(Thrown::new("RuntimeException", "Foo", 0))
        .at(file!(), i64::from(line));
    let message = format_with_exception(&JsonFormatter::default(), e);
    assert_context_contains_formatted_exception(
        &formatted("RuntimeException", "Foo", line, None),
        &message,
    );
}

#[test]
fn testBasePathWithException() {
    let mut formatter = JsonFormatter::default();
    formatter.normalizer_mut().set_base_path("/app");
    let e = ThrowableObject::new(Thrown::new("RuntimeException", "Foo", 0))
        .at("/app/tests/Monolog/Formatter/JsonFormatterTest.php", 127);
    let message = format_with_exception(&formatter, e);
    assert!(message.contains("\"file\":\"tests/Monolog/Formatter/JsonFormatterTest.php:127\""));
}

#[test]
fn testDefFormatWithPreviousException() {
    let previous_line = line!() + 1;
    let previous = ThrowableObject::new(Thrown::new("LogicException", "Wut?", 0))
        .at(file!(), i64::from(previous_line));
    let line = line!() + 1;
    let e = ThrowableObject::new(Thrown::new("RuntimeException", "Foo", 0))
        .at(file!(), i64::from(line))
        .with_previous(previous);
    let message = format_with_exception(&JsonFormatter::default(), e);
    let previous = formatted("LogicException", "Wut?", previous_line, None);
    assert_context_contains_formatted_exception(
        &formatted("RuntimeException", "Foo", line, Some(&previous)),
        &message,
    );
}

#[test]
fn testDefFormatWithThrowable() {
    let line = line!() + 1;
    let e = ThrowableObject::new(Thrown::new("Error", "Foo", 0)).at(file!(), i64::from(line));
    let message = format_with_exception(&JsonFormatter::default(), e);
    assert_context_contains_formatted_exception(&formatted("Error", "Foo", line, None), &message);
}

#[test]
fn testMaxNormalizeDepth() {
    let mut formatter = JsonFormatter::new(BatchMode::Json, true);
    formatter.normalizer_mut().set_max_normalize_depth(1);
    let e = ThrowableObject::new(Thrown::new("Error", "Foo", 0));
    let message = format_with_exception(&formatter, e);
    assert_context_contains_formatted_exception(
        "\"Over 1 levels deep, aborting normalization\"",
        &message,
    );
}

#[test]
fn testScalarsAndNullBypassMaxNormalizeDepth() {
    let mut formatter = JsonFormatter::new(BatchMode::Json, false);
    formatter.normalizer_mut().set_max_normalize_depth(1);
    let formatted = formatter
        .format_json(
            &Record {
                context: array([
                    ("scalar", "value".into()),
                    ("int", 42_i64.into()),
                    ("null", Value::Null),
                    ("nested", Value::Array(array([("too", "deep".into())]))),
                ]),
                ..Record::default()
            }
            .build(),
        )
        .unwrap();
    assert!(formatted.contains(
        "\"context\":{\"scalar\":\"value\",\"int\":42,\"null\":null,\"nested\":\"Over 1 levels deep, aborting normalization\"}"
    ));
}

#[test]
fn testMaxNormalizeItemCountWith0ItemsMax() {
    let mut formatter = JsonFormatter::new(BatchMode::Json, true);
    formatter.normalizer_mut().set_max_normalize_depth(9);
    formatter.normalizer_mut().set_max_normalize_item_count(0);
    let message = format_with_exception(
        &formatter,
        ThrowableObject::new(Thrown::new("Error", "Foo", 0)),
    );
    assert_eq!(
        "{\"...\":\"Over 0 items (7 total), aborting normalization\"}\n",
        message
    );
}

#[test]
fn testMaxNormalizeItemCountWith2ItemsMax() {
    let mut formatter = JsonFormatter::new(BatchMode::Json, true);
    formatter.normalizer_mut().set_max_normalize_depth(9);
    formatter.normalizer_mut().set_max_normalize_item_count(2);
    let line = line!() + 1;
    let e = ThrowableObject::new(Thrown::new("Error", "Foo", 0)).at(file!(), i64::from(line));
    let message = format_with_exception(&formatter, e);
    assert_eq!(
        format!(
            "{{\"message\":\"foobar\",\"context\":{{\"exception\":{{\"class\":\"Error\",\"message\":\"Foo\",\"code\":0,\"file\":\"{}:{line}\"}}}},\"...\":\"Over 2 items (7 total), aborting normalization\"}}\n",
            file!()
        ),
        message
    );
}

fn context_zero_len(count: i64) -> (usize, bool) {
    let formatter = NormalizerFormatter::default();
    let record = Record {
        level: Level::Critical,
        message: "bar",
        context: PhpArray::list([Value::Array(PhpArray::list((1..=count).map(Value::from)))]),
        ..Record::default()
    }
    .build();
    let formatted = formatter.format(&record).unwrap();
    let zero = formatted
        .as_array()
        .and_then(|a| a.get(&"context".into()))
        .and_then(Value::as_array)
        .and_then(|c| c.get(&0_i64.into()))
        .and_then(Value::as_array)
        .cloned()
        .unwrap();
    (zero.len(), zero.contains_key(&"...".into()))
}

#[test]
fn testNormalizeHandleLargeArraysWithExactly1000Items() {
    assert_eq!((1000, false), context_zero_len(1000));
}

#[test]
fn testNormalizeHandleLargeArrays() {
    assert_eq!((1001, true), context_zero_len(2000));
}

#[test]
fn testEmptyContextAndExtraFieldsCanBeIgnored() {
    let mut formatter = JsonFormatter::new(BatchMode::Json, true);
    formatter.ignore_empty_context_and_extra(true);
    let record = formatter
        .format_json(
            &Record {
                level: Level::Debug,
                message: "Testing",
                datetime: Some(date("2022-02-22 00:00:00")),
                ..Record::default()
            }
            .build(),
        )
        .unwrap();
    assert_eq!(
        "{\"message\":\"Testing\",\"level\":100,\"level_name\":\"DEBUG\",\"channel\":\"test\",\"datetime\":\"2022-02-22T00:00:00+00:00\"}\n",
        record
    );
}

/// `TestJsonNormWithToStringAndJson`.
#[derive(Debug)]
struct ToStringAndJson;

impl PhpObject for ToStringAndJson {
    fn class(&self) -> &'static str {
        "Monolog\\Formatter\\TestJsonNormWithToStringAndJson"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some("SHOULD NOT SHOW UP".into())
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        Some(Ok(Value::Array(PhpArray::list(["json serialized".into()]))))
    }
}

#[test]
fn testFormatObjects() {
    let formatter = JsonFormatter::default();
    let record = formatter
        .format_json(
            &Record {
                level: Level::Debug,
                message: "Testing",
                datetime: Some(date("2022-02-22 00:00:00")),
                context: array([
                    (
                        "public",
                        Value::new_object(GenericObject::new(
                            "Monolog\\Formatter\\TestJsonNormPublic",
                            array([("foo", "fooValue".into())]),
                        )),
                    ),
                    (
                        "private",
                        Value::new_object(GenericObject::new(
                            "Monolog\\Formatter\\TestJsonNormPrivate",
                            PhpArray::new(),
                        )),
                    ),
                    ("withToStringAndJson", Value::new_object(ToStringAndJson)),
                    (
                        "withToString",
                        StringableObject::object(
                            "Monolog\\Formatter\\TestJsonNormWithToString",
                            "stringified",
                        ),
                    ),
                ]),
                ..Record::default()
            }
            .build(),
        )
        .unwrap();
    assert_eq!(
        "{\"message\":\"Testing\",\"context\":{\"public\":{\"foo\":\"fooValue\"},\"private\":{},\"withToStringAndJson\":[\"json serialized\"],\"withToString\":\"stringified\"},\"level\":100,\"level_name\":\"DEBUG\",\"channel\":\"test\",\"datetime\":\"2022-02-22T00:00:00+00:00\",\"extra\":{}}\n",
        record
    );
}

#[test]
fn testCanNormalizeIncompleteObject() {
    let formatter = JsonFormatter::default();
    let record = Record {
        context: array([("object", incomplete_object())]),
        datetime: Some(date("2022-02-22 00:00:00")),
        ..Record::default()
    }
    .build();
    let result = formatter.format(&record).unwrap();
    assert_eq!(
        Value::from(
            "{\"message\":\"test\",\"context\":{\"object\":{\"__PHP_Incomplete_Class_Name\":\"Monolog\\\\TestClass\"}},\"level\":300,\"level_name\":\"WARNING\",\"channel\":\"test\",\"datetime\":\"2022-02-22T00:00:00+00:00\",\"extra\":{}}\n"
        ),
        result
    );
}

#[test]
fn testDefFormatWithResource() {
    // PHP opens a directory with opendir(); its resource is a stream too.
    let resource = stream::temp_stream(b"");
    let formatter = JsonFormatter::new(BatchMode::Json, false);
    let record = Record {
        context: array([("field_resource", Value::Resource(resource))]),
        ..Record::default()
    }
    .build();
    assert_eq!(
        Value::from(format!(
            "{{\"message\":\"test\",\"context\":{{\"field_resource\":\"[resource(stream)]\"}},\"level\":300,\"level_name\":\"WARNING\",\"channel\":\"test\",\"datetime\":\"{}\",\"extra\":{{}}}}",
            record.datetime.format("Y-m-d\\TH:i:s.uP")
        )),
        formatter.format(&record).unwrap()
    );
}

#[test]
fn testNormalizeHandleExceptionInToString() {
    let formatter = JsonFormatter::default();
    let record = Record {
        level: Level::Critical,
        message: "bar",
        datetime: Some(date("2025-05-19 00:00:00")),
        channel: "test",
        context: array([(
            "object",
            Value::new_object(FailingToString {
                class: "Monolog\\Formatter\\TestJsonNormWithFailingToString",
                thrown: Thrown::new("Exception", "Whatever", 0),
            }),
        )]),
        ..Record::default()
    }
    .build();
    assert_eq!(
        Value::from(
            "{\"message\":\"bar\",\"context\":{\"object\":\"Monolog\\\\Formatter\\\\TestJsonNormWithFailingToString\"},\"level\":500,\"level_name\":\"CRITICAL\",\"channel\":\"test\",\"datetime\":\"2025-05-19T00:00:00+00:00\",\"extra\":{}}\n"
        ),
        formatter.format(&record).unwrap()
    );
}

#[test]
fn testFormatUsesRfc5424LevelWhenOptedIn() {
    let mut formatter = JsonFormatter::new(BatchMode::Json, false);
    formatter.normalizer_mut().use_rfc5424_level(true);
    let record = Record::default().build();

    let decoded = json_decode(&formatter.format_json(&record).unwrap());
    assert_eq!(Value::Int(4), get(&decoded, "level"));
    assert_eq!(Value::from("WARNING"), get(&decoded, "level_name"));

    let batch = formatter
        .format_batch(&[
            get_record(Level::Debug, "test"),
            get_record(Level::Emergency, "test"),
        ])
        .unwrap();
    let batch = json_decode(&ops::to_string(&batch).unwrap().to_string_lossy());
    let levels: Vec<Value> = batch
        .values()
        .map(|record| match record {
            Value::Array(record) => get(record, "level"),
            other => other.clone(),
        })
        .collect();
    assert_eq!(vec![Value::Int(7), Value::Int(0)], levels);

    formatter.normalizer_mut().use_rfc5424_level(false);
    let decoded = json_decode(&formatter.format_json(&record).unwrap());
    assert_eq!(Value::Int(300), get(&decoded, "level"));
}

/// `new class implements JsonSerializable`, whose `jsonSerialize()` throws.
#[derive(Debug)]
struct FailingJsonSerialize;

impl PhpObject for FailingJsonSerialize {
    fn class(&self) -> &'static str {
        "JsonSerializable@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        Some(Err(Thrown::new(
            "RuntimeException",
            "Serialization failed",
            0,
        )))
    }
}

#[test]
fn testFormatBatchNewlinesRestoresNewlineWhenFormattingFails() {
    let formatter = JsonFormatter::new(BatchMode::Newlines, true);
    let failing = Record {
        context: array([("foo", Value::new_object(FailingJsonSerialize))]),
        ..Record::default()
    };
    let thrown = formatter
        .format_batch(&[Record::default().build(), failing.build()])
        .unwrap_err();
    assert_eq!("Serialization failed", thrown.message.to_string());

    let line = formatter.format_json(&Record::default().build()).unwrap();
    assert!(line.ends_with('\n'), "{line}");
}

#[test]
fn testNonFiniteFloatsAreNotEncodedAsZero() {
    let formatter = JsonFormatter::new(BatchMode::Json, false);
    let record = Record {
        context: array([
            ("inf", Value::Float(f64::INFINITY)),
            ("-inf", Value::Float(f64::NEG_INFINITY)),
            ("nan", Value::Float(f64::NAN)),
            (
                "nested",
                Value::Array(array([("inf", Value::Float(f64::INFINITY))])),
            ),
            ("float", Value::Float(1.5)),
        ]),
        ..Record::default()
    }
    .build();

    let decoded = json_decode(&formatter.format_json(&record).unwrap());
    assert_eq!(
        Value::Array(array([
            ("inf", "INF".into()),
            ("-inf", "-INF".into()),
            ("nan", "NaN".into()),
            ("nested", Value::Array(array([("inf", "INF".into())]))),
            ("float", Value::Float(1.5)),
        ])),
        get(&decoded, "context")
    );
}

#[test]
fn testNormalizingIncompleteObjectTriggersNoDeprecation() {
    let record = Record {
        context: array([("object", incomplete_object())]),
        ..Record::default()
    }
    .build();
    php_error::error_clear_last();
    JsonFormatter::default().format_json(&record).unwrap();
    assert_eq!(None, php_error::error_get_last());
}

#[test]
fn testFormatEnumsWithoutBackingValue() {
    let class = |name: &str| format!("Monolog\\Formatter\\{name}");
    let record = Record {
        level: Level::Debug,
        message: "Testing",
        datetime: Some(date("2022-02-22 00:00:00")),
        context: array([
            (
                "unit",
                Value::Object(EnumCase::new(class("TestJsonUnitEnum"), "Foo", None).object()),
            ),
            (
                "backed",
                Value::Object(
                    EnumCase::new(class("TestJsonBackedEnum"), "Bar", Some("bar".into())).object(),
                ),
            ),
        ]),
        ..Record::default()
    }
    .build();
    assert_eq!(
        "{\"message\":\"Testing\",\"context\":{\"unit\":\"Foo\",\"backed\":\"bar\"},\"level\":100,\"level_name\":\"DEBUG\",\"channel\":\"test\",\"datetime\":\"2022-02-22T00:00:00+00:00\",\"extra\":{}}\n",
        JsonFormatter::default().format_json(&record).unwrap()
    );
}
