//! MongoDBFormatterTest.php at monolog/monolog e371dd28. PHP's
//! `MongoDB\BSON` objects are `BsonObject`s around `bson` crate values;
//! the reflection on private properties reads the formatter's getters.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/MongoDBFormatterTest.php

use bson::Bson;
use bson::oid::ObjectId;
use php2rs_compatibility_tools::date;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_seldaek_monolog::formatter::{BsonObject, FormatterInterface, MongoDBFormatter};
use php2rs_seldaek_monolog::throwable::ThrowableObject;
use php2rs_seldaek_monolog::{JsonSerializableDateTimeImmutable, Level, LogRecord};
use rstest::rstest;

use crate::support::Record;

/// `new \DateTimeImmutable($text)`.
fn date_time(text: &str) -> date::DateTimeImmutable {
    date::DateTimeImmutable::new(text, None).unwrap()
}

/// `getRecord(message: 'some log message', context: ..., level:
/// Warning, channel: 'test', datetime: ...)`.
fn record(context: PhpArray, datetime: &str) -> LogRecord {
    Record {
        message: "some log message",
        context,
        level: Level::Warning,
        channel: "test",
        datetime: Some(JsonSerializableDateTimeImmutable::from_date(
            true,
            date_time(datetime),
        )),
        ..Record::default()
    }
    .build()
}

fn array<const N: usize>(entries: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// `$formattedRecord[$key]`.
fn get(value: &Value, key: &str) -> Value {
    match value {
        Value::Array(array) => array.get(&key.into()).cloned().unwrap_or_default(),
        _ => Value::Null,
    }
}

/// `(string) $value` of a BSON object, or its class when there is none.
fn bson_string(value: &Value) -> Option<String> {
    let Value::Object(object) = value else {
        return None;
    };
    object
        .to_php_string()
        .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned())
}

fn class(value: &Value) -> Option<String> {
    match value {
        Value::Object(object) => Some(object.class().to_owned()),
        _ => None,
    }
}

#[rstest]
#[case::one(1, true, 1, true)]
#[case::zero(0, false, 0, false)]
fn testConstruct(
    #[case] trace_depth: i64,
    #[case] trace_as_string: bool,
    #[case] expected_trace_depth: i64,
    #[case] expected_trace_as_string: bool,
) {
    let formatter = MongoDBFormatter::new(trace_depth, trace_as_string);

    assert_eq!(
        (expected_trace_as_string, expected_trace_depth),
        (
            formatter.exception_trace_as_string(),
            formatter.max_nesting_level()
        )
    );
}

#[rstest]
fn testSimpleFormat() {
    let record = record(PhpArray::new(), "2016-01-21T21:11:30.123456+00:00");

    let formatted = MongoDBFormatter::default().format(&record).unwrap();

    let Value::Array(array) = &formatted else {
        panic!("not an array");
    };
    assert_eq!(
        (
            7,
            Value::from("some log message"),
            Value::Array(PhpArray::new()),
            Value::from(300),
            Value::from("WARNING"),
            Value::from("test"),
            Some("MongoDB\\BSON\\UTCDateTime".to_owned()),
            Some("1453410690123".to_owned()),
            Value::Array(PhpArray::new()),
        ),
        (
            array.len(),
            get(&formatted, "message"),
            get(&formatted, "context"),
            get(&formatted, "level"),
            get(&formatted, "level_name"),
            get(&formatted, "channel"),
            class(&get(&formatted, "datetime")),
            bson_string(&get(&formatted, "datetime")),
            get(&formatted, "extra"),
        )
    );
}

#[rstest]
fn testRecursiveFormat() {
    let some_object = StdClass::object(array([
        ("foo", "something".into()),
        ("bar", "stuff".into()),
    ]));
    let record = record(
        array([
            (
                "stuff",
                Value::new_object(date_time("1969-01-21T21:11:30.213000+00:00")),
            ),
            ("some_object", some_object),
            ("context_string", "some string".into()),
            ("context_int", 123_456.into()),
            (
                "except",
                ThrowableObject::new(Thrown::new("Exception", "exception message", 987)).object(),
            ),
        ]),
        "2016-01-21T21:11:30.213000+00:00",
    );

    let formatted = MongoDBFormatter::default().format(&record).unwrap();
    let context = get(&formatted, "context");
    let except = get(&context, "except");

    let Value::Array(context_array) = &context else {
        panic!("not an array");
    };
    let Value::Array(except_array) = &except else {
        panic!("not an array");
    };
    assert_eq!(
        (
            5,
            Some("MongoDB\\BSON\\UTCDateTime".to_owned()),
            Some("-29731710213".to_owned()),
            Value::Array(array([
                ("foo", "something".into()),
                ("bar", "stuff".into()),
                ("class", "stdClass".into()),
            ])),
            Value::from("some string"),
            Value::from(123_456),
            5,
            Value::from("exception message"),
            Value::from(987),
            true,
            true,
            Value::from("Exception"),
        ),
        (
            context_array.len(),
            class(&get(&context, "stuff")),
            bson_string(&get(&context, "stuff")),
            get(&context, "some_object"),
            get(&context, "context_string"),
            get(&context, "context_int"),
            except_array.len(),
            get(&except, "message"),
            get(&except, "code"),
            matches!(get(&except, "file"), Value::String(_)),
            matches!(get(&except, "trace"), Value::String(_)),
            get(&except, "class"),
        )
    );
}

#[rstest]
#[case::depth_array(
    2,
    array([(
        "nest2",
        Value::Array(array([
            ("property", "anything".into()),
            (
                "nest3",
                Value::Array(array([("nest4", "value".into()), ("property", "nothing".into())])),
            ),
        ])),
    )]),
    array([(
        "nest2",
        Value::Array(array([("property", "anything".into()), ("nest3", "[...]".into())])),
    )])
)]
#[case::depth_array_infinite_nesting(
    0,
    array([(
        "nest2",
        Value::Array(array([
            ("property", "something".into()),
            (
                "nest3",
                Value::Array(array([
                    ("property", "anything".into()),
                    ("nest4", Value::Array(array([("property", "nothing".into())]))),
                ])),
            ),
        ])),
    )]),
    array([(
        "nest2",
        Value::Array(array([
            ("property", "something".into()),
            (
                "nest3",
                Value::Array(array([
                    ("property", "anything".into()),
                    ("nest4", Value::Array(array([("property", "nothing".into())]))),
                ])),
            ),
        ])),
    )])
)]
#[case::depth_objects(
    2,
    array([(
        "nest2",
        StdClass::object(array([
            ("property", "anything".into()),
            (
                "nest3",
                StdClass::object(array([
                    ("property", "nothing".into()),
                    ("nest4", "invisible".into()),
                ])),
            ),
        ])),
    )]),
    array([(
        "nest2",
        Value::Array(array([
            ("property", "anything".into()),
            ("nest3", "[...]".into()),
            ("class", "stdClass".into()),
        ])),
    )])
)]
fn testFormatDepthArray(
    #[case] max_nesting_level: i64,
    #[case] context: PhpArray,
    #[case] expected: PhpArray,
) {
    let record = record(context, "2016-01-21T21:11:30.123456+00:00");

    let formatted = MongoDBFormatter::new(max_nesting_level, true)
        .format(&record)
        .unwrap();

    assert_eq!(Value::Array(expected), get(&formatted, "context"));
}

#[rstest]
fn testFormatDepthException() {
    let record = record(
        array([(
            "nest2",
            ThrowableObject::new(Thrown::new("Exception", "exception message", 987)).object(),
        )]),
        "2016-01-21T21:11:30.123456+00:00",
    );

    let formatted = MongoDBFormatter::new(2, false).format(&record).unwrap();
    let nest2 = get(&get(&formatted, "context"), "nest2");

    assert_eq!(
        (
            Value::from("exception message"),
            Value::from(987),
            Value::from("[...]")
        ),
        (
            get(&nest2, "message"),
            get(&nest2, "code"),
            get(&nest2, "trace")
        )
    );
}

#[rstest]
fn testBsonTypes() {
    let record = record(
        array([
            (
                "objectid",
                BsonObject(Bson::ObjectId(ObjectId::new())).object(),
            ),
            (
                "nest",
                Value::Array(array([
                    (
                        "timestamp",
                        BsonObject(Bson::DateTime(bson::DateTime::now())).object(),
                    ),
                    (
                        "regex",
                        BsonObject(Bson::RegularExpression(bson::Regex {
                            pattern: "pattern".try_into().unwrap(),
                            options: "".try_into().unwrap(),
                        }))
                        .object(),
                    ),
                ])),
            ),
        ]),
        "2016-01-21T21:11:30.123456+00:00",
    );

    let formatted = MongoDBFormatter::default().format(&record).unwrap();
    let context = get(&formatted, "context");

    assert_eq!(
        (
            Some("MongoDB\\BSON\\ObjectId".to_owned()),
            Some("MongoDB\\BSON\\UTCDateTime".to_owned()),
            Some("MongoDB\\BSON\\Regex".to_owned()),
        ),
        (
            class(&get(&context, "objectid")),
            class(&get(&get(&context, "nest"), "timestamp")),
            class(&get(&get(&context, "nest"), "regex")),
        )
    );
}
