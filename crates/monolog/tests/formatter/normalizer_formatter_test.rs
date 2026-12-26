//! NormalizerFormatterTest.php at monolog/monolog e371dd28 (all but the
//! tests of PHP references). Names and assertions are PHPUnit's; the tests
//! that need PHP's own traces check recorded traces.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/NormalizerFormatterTest.php

use php2rs_compatibility_tools::value::object::{
    EnumCase, GenericObject, StdClass, StringableObject,
};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, stream};
use php2rs_seldaek_monolog::formatter::{FormatterInterface, NormalizerFormatter};
use php2rs_seldaek_monolog::throwable::{Frame, ThrowableObject};
use php2rs_seldaek_monolog::{Level, LogRecord, php_error};

use crate::support::{
    FailingToString, Record, array, date, get, incomplete_object, soap_detail_object, soap_fault,
    today,
};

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

/// `$formatter->format($record)['context'][$key]` for a record with
/// `$value` in its context under `$key`.
fn formatted_context(formatter: &NormalizerFormatter, key: &str, value: Value) -> Value {
    let record = Record {
        context: array([(key, value)]),
        ..Record::default()
    }
    .build();
    let Value::Array(formatted) = formatter.format(&record).unwrap() else {
        panic!("not an array");
    };
    formatted
        .get(&"context".into())
        .and_then(Value::as_array)
        .and_then(|context| context.get(&key.into()))
        .cloned()
        .unwrap_or_default()
}

#[test]
fn testCanNormalizeIncompleteObject() {
    let formatter = NormalizerFormatter::default();
    assert_eq!(
        formatted_context(&formatter, "object", incomplete_object()),
        Value::Array(array([(
            "__PHP_Incomplete_Class",
            "Monolog\\TestClass".into()
        )]))
    );
}

#[test]
fn testConvertsInvalidEncodingAsLatin9() {
    let formatter = NormalizerFormatter::default();
    let res = formatter
        .to_json(
            &Value::Array(array([(
                "message",
                Value::string(&b"\xA4\xA6\xA8\xB4\xB8\xBC\xBD\xBE"[..]),
            )])),
            false,
        )
        .unwrap();
    assert_eq!(
        "{\"message\":\"\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\"}",
        res
    );
}

#[test]
fn testIgnoresInvalidEncoding() {
    let formatter = NormalizerFormatter::default();
    // send an invalid unicode sequence as a object that can't be cleaned
    let record = StdClass::object(array([("message", Value::string(&b"\xB1\x31"[..]))]));
    assert_eq!(
        "{\"message\":\"\u{fffd}1\"}",
        formatter.to_json(&record, false).unwrap()
    );
}

#[test]
fn testToJsonIgnoresInvalidTypes() {
    // set up the invalid data
    let resource = stream::fopen(file!().as_bytes(), b"r")
        .ok()
        .flatten()
        .unwrap_or_else(|| stream::temp_stream(b""));
    let formatter = NormalizerFormatter::default();
    let res = formatter
        .to_json(
            &Value::Array(PhpArray::list([Value::Resource(resource)])),
            true,
        )
        .unwrap();
    assert_eq!("[null]", res);
}

#[test]
fn testFormatToStringExceptionHandle() {
    let formatter = NormalizerFormatter::new(Some("Y-m-d"));
    let object = Value::new_object(FailingToString {
        class: "Monolog\\Formatter\\TestToStringError",
        thrown: Thrown::new("RuntimeException", "Could not convert to string", 0),
    });
    assert_eq!(
        formatted_context(&formatter, "myObject", object),
        Value::Array(array([(
            "Monolog\\Formatter\\TestToStringError",
            Value::Array(PhpArray::new())
        )]))
    );
}

/// `normalizeValue(['exception' => $e])['exception']` without the trace.
fn normalized_soap_fault(e: ThrowableObject) -> Value {
    let formatter = NormalizerFormatter::new(Some("Y-m-d"));
    let formatted = formatter
        .normalize_value(&Value::Array(array([("exception", e.object())])))
        .unwrap();
    let mut exception = formatted
        .as_array()
        .and_then(|formatted| formatted.get(&"exception".into()))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    exception.remove(&"trace".into());
    Value::Array(exception)
}

/// The normalized `SoapFault` thrown at `line` with `detail`.
fn expected_soap_fault(line: u32, detail: &str) -> Value {
    Value::Array(array([
        ("class", "SoapFault".into()),
        ("message", "bar".into()),
        ("code", 0.into()),
        ("file", format!("{}:{line}", file!()).into()),
        ("faultcode", "foo".into()),
        ("faultactor", "hello".into()),
        ("detail", detail.into()),
    ]))
}

#[test]
fn testFormatSoapFaultException() {
    let line = line!();
    let first = normalized_soap_fault(soap_fault(file!(), line, "world".into()));
    let second = normalized_soap_fault(soap_fault(file!(), line, soap_detail_object()));
    assert_eq!(
        (first, second),
        (
            expected_soap_fault(line, "world"),
            expected_soap_fault(line, "{\"bar\":{\"biz\":\"baz\"},\"foo\":\"world\"}")
        )
    );
}

/// The tests that need PHP's own traces: the exceptions are rebuilt from
/// the traces PHP 8.4.27 gave them (`oracle/recorders/normalizer_traces.php`,
/// in `tests/data/normalizer_traces.json`), and the formatter must
/// normalize them as monolog/monolog 3.14.0 did. The paths are the
/// recorder's Linux paths, so these run on Unix only.
#[cfg(unix)]
mod recorded_traces {
    use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, json};
    use php2rs_seldaek_monolog::formatter::NormalizerFormatter;
    use php2rs_seldaek_monolog::throwable::{Frame, ThrowableObject};
    use rstest::rstest;

    use crate::support::array;

    /// The recorded case `name`.
    fn case(name: &str) -> PhpArray {
        let data = json::decode_assoc(include_bytes!("../data/normalizer_traces.json"), 512, false)
            .unwrap();
        data.as_array()
            .and_then(|cases| cases.get(&name.into()))
            .and_then(Value::as_array)
            .cloned()
            .unwrap()
    }

    /// A string field, if set.
    fn text(data: &PhpArray, key: &str) -> Option<String> {
        data.get(&key.into())
            .and_then(Value::to_php_string)
            .map(|text| text.to_string_lossy().into_owned())
    }

    /// An integer field, if set.
    fn int(data: &PhpArray, key: &str) -> Option<i64> {
        match data.get(&key.into()) {
            Some(Value::Int(value)) => Some(*value),
            _ => None,
        }
    }

    /// The recorded exception, with its trace and previous exceptions.
    fn exception(data: &PhpArray) -> ThrowableObject {
        let trace = data
            .get(&"trace".into())
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |frames| {
                frames
                    .iter()
                    .filter_map(|(_, frame)| frame.as_array())
                    .map(|frame| Frame {
                        file: text(frame, "file"),
                        line: int(frame, "line"),
                        function: text(frame, "function").unwrap_or_default(),
                        class: text(frame, "class"),
                        call_type: text(frame, "type"),
                    })
                    .collect()
            });
        let thrown = Thrown::new(
            text(data, "class").unwrap_or_default(),
            text(data, "message").unwrap_or_default(),
            int(data, "code").unwrap_or_default(),
        );
        let e = ThrowableObject::new(thrown)
            .at(
                text(data, "file").unwrap_or_default(),
                int(data, "line").unwrap_or_default(),
            )
            .with_trace(trace);
        match data.get(&"previous".into()).and_then(Value::as_array) {
            Some(previous) => e.with_previous(exception(previous)),
            None => e,
        }
    }

    #[rstest]
    #[case::testExceptionTraceDoesNotLeakCallUserFuncArgs(
        "testExceptionTraceDoesNotLeakCallUserFuncArgs"
    )]
    #[case::testExceptionTraceIsNotEmptiedByFramesWithoutFileAndLine(
        "testExceptionTraceIsNotEmptiedByFramesWithoutFileAndLine"
    )]
    #[case::testExceptionTraceOnlyStripsTheBasePathOnceFromFramesWithoutFileAndLine(
        "testExceptionTraceOnlyStripsTheBasePathOnceFromFramesWithoutFileAndLine"
    )]
    #[case::testExceptionTraceReportsAClosureCalledByAnInternalFunctionWithItsClass(
        "testExceptionTraceReportsAClosureCalledByAnInternalFunctionWithItsClass"
    )]
    #[case::testExceptionTraceReportsFramesWithoutFileAndLine(
        "testExceptionTraceReportsFramesWithoutFileAndLine"
    )]
    #[case::testExceptionTraceReportsFramesWithoutFileAndLineOrClass(
        "testExceptionTraceReportsFramesWithoutFileAndLineOrClass"
    )]
    #[case::testExceptionTraceStripsTheAnonymousClassDeclarationSite(
        "testExceptionTraceStripsTheAnonymousClassDeclarationSite"
    )]
    #[case::testExceptionTraceStripsTheAnonymousClassDeclarationSiteFromClosureNames(
        "testExceptionTraceStripsTheAnonymousClassDeclarationSiteFromClosureNames"
    )]
    #[case::testExceptionTraceStripsTheBasePathFromFramesWithoutFileAndLine(
        "testExceptionTraceStripsTheBasePathFromFramesWithoutFileAndLine"
    )]
    #[case::testExceptionTraceWithArgs("testExceptionTraceWithArgs")]
    #[case::testMaxTraceLengthWithBasePath("testMaxTraceLengthWithBasePath")]
    #[case::testMaxTraceLengthWithPreviousException("testMaxTraceLengthWithPreviousException")]
    fn recorded_trace(#[case] name: &str) {
        let data = case(name);
        let mut formatter = NormalizerFormatter::default();
        if let Some(base_path) = text(&data, "base_path") {
            formatter.set_base_path(&base_path);
        }
        formatter.set_max_trace_length(int(&data, "max_trace_length"));
        let e = exception(
            data.get(&"exception".into())
                .and_then(Value::as_array)
                .unwrap(),
        );
        let formatted = formatter
            .normalize_value(&Value::Array(array([("exception", e.object())])))
            .unwrap();
        assert_eq!(
            formatted
                .as_array()
                .and_then(|formatted| formatted.get(&"exception".into())),
            data.get(&"formatted".into())
        );
    }
}

#[test]
fn testFormatEnumsWithoutBackingValue() {
    let (unit, backed) = (
        "Monolog\\Formatter\\TestUnitEnumNorm",
        "Monolog\\Formatter\\TestBackedEnumNorm",
    );
    let record = Record {
        message: "foo",
        channel: "meh",
        context: array([
            (
                "unit",
                Value::Object(EnumCase::new(unit, "Foo", None).object()),
            ),
            (
                "backed",
                Value::Object(EnumCase::new(backed, "Bar", Some("bar".into())).object()),
            ),
        ]),
        ..Record::default()
    }
    .build();
    let formatted = NormalizerFormatter::new(Some("Y-m-d"))
        .normalize_record(&record)
        .unwrap();
    assert_eq!(
        Value::Array(array([
            ("unit", Value::Array(array([(unit, "Foo".into())]))),
            ("backed", Value::Array(array([(backed, "bar".into())]))),
        ])),
        get(&formatted, "context")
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
    NormalizerFormatter::default().format(&record).unwrap();
    assert_eq!(None, php_error::error_get_last());
}
