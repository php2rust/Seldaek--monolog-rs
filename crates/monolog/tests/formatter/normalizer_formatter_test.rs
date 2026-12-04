//! NormalizerFormatterTest.php at monolog/monolog d7059e4c (the tests
//! that do not need PHP's own traces, `SoapFault`, references or
//! `__PHP_Incomplete_Class`). Names and assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/NormalizerFormatterTest.php

use monolog::formatter::{FormatterInterface, NormalizerFormatter};
use monolog::throwable::{Frame, ThrowableObject};
use monolog::{Level, LogRecord};
use php_value::object::{GenericObject, StringableObject};
use php_value::{PhpArray, Thrown, Value, stream};

use crate::support::{Record, array, date, today};

fn record_with_exception(formatter: &NormalizerFormatter, e: ThrowableObject) -> PhpArray {
    let record: LogRecord = Record {
        level: Level::Critical,
        message: "foobar",
        channel: "core",
        context: array([("exception", e.object())]),
        datetime: Some(date("2022-02-22 00:00:00")),
        ..Record::default()
    }
    .build();
    match formatter.format(&record).unwrap() {
        Value::Array(array) => array,
        other => panic!("not an array: {other:?}"),
    }
}

fn error() -> ThrowableObject {
    ThrowableObject::new(Thrown::new("Error", "Foo", 0)).at(file!(), i64::from(line!()))
}

#[test]
fn testFormat() {
    let formatter = NormalizerFormatter::new(Some("Y-m-d"));
    let foo = Value::new_object(GenericObject::new(
        "Monolog\\Formatter\\TestFooNorm",
        array([("foo", "fooValue".into())]),
    ));
    let bar = StringableObject::object("Monolog\\Formatter\\TestBarNorm", "bar");
    let resource = stream::fopen(b"php://memory", b"rb").unwrap().unwrap();
    let formatted = formatter
        .format(
            &Record {
                level: Level::Error,
                message: "foo",
                channel: "meh",
                extra: array([
                    ("foo", foo),
                    ("bar", bar),
                    ("baz", Value::Array(PhpArray::new())),
                    ("res", Value::Resource(resource)),
                ]),
                context: array([
                    ("foo", "bar".into()),
                    ("baz", "qux".into()),
                    ("inf", f64::INFINITY.into()),
                    ("-inf", f64::NEG_INFINITY.into()),
                    ("nan", f64::NAN.into()),
                ]),
                ..Record::default()
            }
            .build(),
        )
        .unwrap();
    let expected = array([
        ("message", "foo".into()),
        (
            "context",
            Value::Array(array([
                ("foo", "bar".into()),
                ("baz", "qux".into()),
                ("inf", "INF".into()),
                ("-inf", "-INF".into()),
                ("nan", "NaN".into()),
            ])),
        ),
        ("level", 400_i64.into()),
        ("level_name", "ERROR".into()),
        ("channel", "meh".into()),
        ("datetime", today().into()),
        (
            "extra",
            Value::Array(array([
                (
                    "foo",
                    Value::Array(array([(
                        "Monolog\\Formatter\\TestFooNorm",
                        Value::Array(array([("foo", "fooValue".into())])),
                    )])),
                ),
                (
                    "bar",
                    Value::Array(array([("Monolog\\Formatter\\TestBarNorm", "bar".into())])),
                ),
                ("baz", Value::Array(PhpArray::new())),
                ("res", "[resource(stream)]".into()),
            ])),
        ),
    ]);
    assert_eq!(Value::Array(expected), formatted);
}

#[test]
fn testFormatExceptions() {
    let formatter = NormalizerFormatter::new(Some("Y-m-d"));
    let frames = (0..6)
        .map(|n| Frame {
            file: Some(format!("/app/f{n}.php")),
            line: Some(n),
            ..Frame::default()
        })
        .collect();
    let previous = ThrowableObject::new(Thrown::new("LogicException", "bar", 0));
    let line = i64::from(line!()) + 1;
    let e2 = ThrowableObject::new(Thrown::new("RuntimeException", "foo", 0))
        .at(file!(), line)
        .with_trace(frames)
        .with_previous(previous);
    let formatted = formatter
        .normalize_value(&Value::Array(array([("exception", e2.object())])))
        .unwrap();
    let Some(Value::Array(mut exception)) = formatted
        .as_array()
        .and_then(|a| a.get(&"exception".into()))
        .cloned()
    else {
        panic!("no exception");
    };
    let trace = exception.remove(&"trace".into());
    let previous = exception.remove(&"previous".into());
    assert!(
        trace
            .and_then(|t| t.as_array().map(PhpArray::len))
            .unwrap_or(0)
            > 5
    );
    assert!(previous.is_some());
    assert_eq!(
        array([
            ("class", "RuntimeException".into()),
            ("message", "foo".into()),
            ("code", 0_i64.into()),
            ("file", format!("{}:{line}", file!()).into()),
        ]),
        exception
    );
}

#[test]
fn testFormatExceptionWithBasePath() {
    let mut formatter = NormalizerFormatter::new(Some("Y-m-d"));
    formatter.set_base_path("/app");
    let e = ThrowableObject::new(Thrown::new("LogicException", "bar", 0))
        .at(
            "/app/tests/Monolog/Formatter/NormalizerFormatterTest.php",
            87,
        )
        .with_trace(vec![
            Frame {
                file: Some("/app/vendor/phpunit/phpunit/src/Framework/TestCase.php".into()),
                line: Some(1),
                ..Frame::default()
            },
            Frame {
                file: Some("/app/vendor/phpunit/phpunit/src/Framework/TestCase.php".into()),
                line: Some(2),
                ..Frame::default()
            },
        ]);
    let formatted = formatter
        .normalize_value(&Value::Array(array([("exception", e.object())])))
        .unwrap();
    let exception = formatted
        .as_array()
        .and_then(|a| a.get(&"exception".into()))
        .and_then(Value::as_array)
        .cloned()
        .unwrap();
    let trace = exception
        .get(&"trace".into())
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(
        (
            Some(&Value::from(
                "tests/Monolog/Formatter/NormalizerFormatterTest.php:87"
            )),
            Some(&Value::from(
                "vendor/phpunit/phpunit/src/Framework/TestCase.php:1"
            )),
            Some(&Value::from(
                "vendor/phpunit/phpunit/src/Framework/TestCase.php:2"
            )),
        ),
        (
            exception.get(&"file".into()),
            trace.get(&0_i64.into()),
            trace.get(&1_i64.into())
        )
    );
}

#[test]
fn testBatchFormat() {
    let formatter = NormalizerFormatter::new(Some("Y-m-d"));
    let formatted = formatter
        .format_batch(&[
            Record {
                level: Level::Critical,
                message: "bar",
                channel: "test",
                ..Record::default()
            }
            .build(),
            Record {
                level: Level::Warning,
                message: "foo",
                channel: "log",
                ..Record::default()
            }
            .build(),
        ])
        .unwrap();
    let one = |message: &str, level: i64, name: &str, channel: &str| {
        Value::Array(array([
            ("message", message.into()),
            ("context", Value::Array(PhpArray::new())),
            ("level", level.into()),
            ("level_name", name.into()),
            ("channel", channel.into()),
            ("datetime", today().into()),
            ("extra", Value::Array(PhpArray::new())),
        ]))
    };
    assert_eq!(
        Value::Array(PhpArray::list([
            one("bar", 500, "CRITICAL", "test"),
            one("foo", 300, "WARNING", "log"),
        ])),
        formatted
    );
}

fn large_array(count: i64) -> Value {
    Value::Array(PhpArray::list((1..=count).map(Value::from)))
}

fn context_zero(formatter: &NormalizerFormatter, count: i64) -> PhpArray {
    let record = Record {
        level: Level::Critical,
        message: "bar",
        context: PhpArray::list([large_array(count)]),
        ..Record::default()
    }
    .build();
    let formatted = formatter.format(&record).unwrap();
    formatted
        .as_array()
        .and_then(|a| a.get(&"context".into()))
        .and_then(Value::as_array)
        .and_then(|c| c.get(&0_i64.into()))
        .and_then(Value::as_array)
        .cloned()
        .unwrap()
}

#[test]
fn testNormalizeHandleLargeArraysWithExactly1000Items() {
    let context = context_zero(&NormalizerFormatter::default(), 1000);
    assert_eq!(
        (1000, false),
        (context.len(), context.contains_key(&"...".into()))
    );
}

#[test]
fn testNormalizeHandleLargeArrays() {
    let context = context_zero(&NormalizerFormatter::default(), 2000);
    assert_eq!(
        (
            1001,
            Some(&Value::from(
                "Over 1000 items (2000 total), aborting normalization"
            ))
        ),
        (context.len(), context.get(&"...".into()))
    );
}

#[test]
fn testMaxNormalizeDepth() {
    let mut formatter = NormalizerFormatter::default();
    formatter.set_max_normalize_depth(1);
    let message = record_with_exception(&formatter, error());
    let context = message
        .get(&"context".into())
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(
        Some(&Value::from("Over 1 levels deep, aborting normalization")),
        context.get(&"exception".into())
    );
}

#[test]
fn testScalarsAndNullBypassMaxNormalizeDepth() {
    let mut formatter = NormalizerFormatter::default();
    formatter.set_max_normalize_depth(1);
    let formatted = formatter
        .format(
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
    let context = formatted
        .as_array()
        .and_then(|a| a.get(&"context".into()))
        .and_then(Value::as_array)
        .cloned()
        .unwrap();
    assert_eq!(
        array([
            ("scalar", "value".into()),
            ("int", 42_i64.into()),
            ("null", Value::Null),
            (
                "nested",
                "Over 1 levels deep, aborting normalization".into()
            ),
        ]),
        context
    );
}

#[test]
fn testMaxNormalizeItemCountWith0ItemsMax() {
    let mut formatter = NormalizerFormatter::default();
    formatter.set_max_normalize_depth(9);
    formatter.set_max_normalize_item_count(0);
    let message = record_with_exception(&formatter, error());
    assert_eq!(
        array([(
            "...",
            "Over 0 items (7 total), aborting normalization".into()
        )]),
        message
    );
}

#[test]
fn testMaxNormalizeItemCountWith2ItemsMax() {
    let mut formatter = NormalizerFormatter::default();
    formatter.set_max_normalize_depth(9);
    formatter.set_max_normalize_item_count(2);
    let mut message = record_with_exception(&formatter, error());
    if let Some(Value::Array(context)) = message.get_mut(&"context".into())
        && let Some(Value::Array(exception)) = context.get_mut(&"exception".into())
    {
        exception.remove(&"trace".into());
        exception.remove(&"file".into());
    }
    assert_eq!(
        array([
            ("message", "foobar".into()),
            (
                "context",
                Value::Array(array([(
                    "exception",
                    Value::Array(array([
                        ("class", "Error".into()),
                        ("message", "Foo".into()),
                        ("code", 0_i64.into()),
                    ])),
                )])),
            ),
            (
                "...",
                "Over 2 items (7 total), aborting normalization".into()
            ),
        ]),
        message
    );
}

#[test]
fn testMaxTraceLengthDefault() {
    assert_eq!(None, NormalizerFormatter::default().get_max_trace_length());
}

#[test]
fn testMaxTraceLengthSetter() {
    let mut formatter = NormalizerFormatter::default();
    formatter.set_max_trace_length(Some(5));
    assert_eq!(Some(5), formatter.get_max_trace_length());
}

fn trace_length(formatter: &NormalizerFormatter, frames: i64) -> usize {
    let e = ThrowableObject::new(Thrown::new("Exception", "x", 0)).with_trace(
        (0..frames)
            .map(|n| Frame {
                file: Some(format!("/f{n}.php")),
                line: Some(n),
                ..Frame::default()
            })
            .collect(),
    );
    let normalized = formatter.normalize_value(&e.object()).unwrap();
    normalized
        .as_array()
        .and_then(|a| a.get(&"trace".into()))
        .and_then(Value::as_array)
        .map_or(0, PhpArray::len)
}

#[test]
fn testMaxTraceLengthLimitsTrace() {
    let mut formatter = NormalizerFormatter::default();
    formatter.set_max_trace_length(Some(2));
    assert_eq!(2, trace_length(&formatter, 10));
}

#[test]
fn testMaxTraceLengthZeroDoesNotIncludeTrace() {
    let mut formatter = NormalizerFormatter::default();
    formatter.set_max_trace_length(Some(0));
    assert_eq!(0, trace_length(&formatter, 10));
}

#[test]
fn testMaxTraceLengthNullAllowsUnlimited() {
    let formatter = NormalizerFormatter::default();
    assert_eq!(10, trace_length(&formatter, 10));
}
