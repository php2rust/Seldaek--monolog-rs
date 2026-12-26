//! ScalarFormatterTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/ScalarFormatterTest.php

use php2rs_compatibility_tools::value::json::{JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_seldaek_monolog::formatter::{FormatterInterface, NormalizerFormatter, ScalarFormatter};
use php2rs_seldaek_monolog::throwable::{Frame, ThrowableObject};
use php2rs_seldaek_monolog::{JsonSerializableDateTimeImmutable, Level, LogRecord, utils};
use rstest::{fixture, rstest};

use crate::support::{Record, array, get};

#[fixture]
fn formatter() -> ScalarFormatter {
    ScalarFormatter::default()
}

/// `buildTrace($e)`: the trace as `NormalizerFormatter` normalizes it.
fn build_trace(e: &ThrowableObject) -> Value {
    match NormalizerFormatter::default()
        .normalize_value(&e.clone().object())
        .unwrap()
    {
        Value::Array(normalized) => normalized
            .get(&"trace".into())
            .cloned()
            .unwrap_or_else(|| Value::Array(PhpArray::new())),
        _ => Value::Array(PhpArray::new()),
    }
}

/// `encodeJson($data)`.
fn encode_json(data: PhpArray) -> Value {
    utils::json_encode(
        &Value::Array(data),
        Some(JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE),
        false,
    )
    .unwrap()
    .into()
}

/// The normalized exception that `testFormat` writes out.
fn exception_array(e: &ThrowableObject) -> Value {
    Value::Array(array([
        ("class", e.class().into()),
        ("message", e.message().into()),
        ("code", e.code().into()),
        ("file", format!("{}:{}", e.file(), e.line()).into()),
        ("trace", build_trace(e)),
    ]))
}

fn format(formatter: &ScalarFormatter, context: PhpArray) -> PhpArray {
    let record: LogRecord = Record {
        context,
        ..Record::default()
    }
    .build();
    match formatter.format(&record).unwrap() {
        Value::Array(formatted) => formatted,
        other => panic!("not an array: {other:?}"),
    }
}

/// `new \Exception('foo')`, thrown from a PHPUnit test method.
fn exception() -> ThrowableObject {
    ThrowableObject::new(Thrown::new("Exception", "foo", 0))
        .at(file!(), i64::from(line!()))
        .with_trace(vec![Frame {
            file: Some("vendor/phpunit/phpunit/src/Framework/TestCase.php".to_owned()),
            line: Some(1_230),
            function: "testFormat".to_owned(),
            class: Some("Monolog\\Formatter\\ScalarFormatterTest".to_owned()),
            call_type: Some("->".to_owned()),
        }])
}

#[rstest]
fn testFormat(formatter: ScalarFormatter) {
    let exception = exception();
    let dt = JsonSerializableDateTimeImmutable::new(true, None);
    let formatted = format(
        &formatter,
        array([
            ("foo", "string".into()),
            ("bar", 1_i64.into()),
            ("baz", false.into()),
            (
                "bam",
                Value::Array(PhpArray::list([1_i64.into(), 2_i64.into(), 3_i64.into()])),
            ),
            ("bat", Value::Array(array([("foo", "bar".into())]))),
            ("bap", dt.clone().object()),
            ("ban", exception.clone().object()),
        ]),
    );
    assert_eq!(
        encode_json(array([
            ("foo", "string".into()),
            ("bar", 1_i64.into()),
            ("baz", false.into()),
            (
                "bam",
                Value::Array(PhpArray::list([1_i64.into(), 2_i64.into(), 3_i64.into()])),
            ),
            ("bat", Value::Array(array([("foo", "bar".into())]))),
            ("bap", dt.to_string().into()),
            ("ban", exception_array(&exception)),
        ])),
        get(&formatted, "context")
    );
}

#[rstest]
fn testFormatWithErrorContext(formatter: ScalarFormatter) {
    let context = array([("file", "foo".into()), ("line", 1_i64.into())]);
    let formatted = format(&formatter, context.clone());
    assert_eq!(encode_json(context), get(&formatted, "context"));
}

#[rstest]
fn testFormatWithExceptionContext(formatter: ScalarFormatter) {
    let exception = exception();
    let formatted = format(
        &formatter,
        array([("exception", exception.clone().object())]),
    );
    assert_eq!(
        encode_json(array([("exception", exception_array(&exception))])),
        get(&formatted, "context")
    );
}

#[rstest]
fn testRfc5424LevelOptIn(mut formatter: ScalarFormatter) {
    let level =
        |formatter: &ScalarFormatter| match formatter.format(&Record::default().build()).unwrap() {
            Value::Array(record) => get(&record, "level"),
            other => other,
        };
    assert_eq!(Value::from(Level::Warning.value()), level(&formatter));

    formatter.normalizer_mut().use_rfc5424_level(true);
    assert_eq!(
        Value::from(Level::Warning.to_rfc5424_level()),
        level(&formatter)
    );
}
