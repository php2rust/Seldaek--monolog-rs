//! PsrLogMessageProcessorTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/PsrLogMessageProcessorTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::{self, DateTime};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value, stream};
use php2rs_seldaek_monolog::processor::{ProcessorInterface, PsrLogMessageProcessor};
use php2rs_seldaek_monolog::{JsonSerializableDateTimeImmutable, Level};
use rstest::rstest;

use crate::support::{Record, array};

/// `$this->getRecord(message: $message, context: $context)`, processed.
fn process(
    processor: &PsrLogMessageProcessor,
    message: &'static str,
    context: PhpArray,
) -> php2rs_seldaek_monolog::LogRecord {
    processor
        .process(
            Record {
                message,
                context,
                ..Record::default()
            }
            .build(),
        )
        .unwrap()
}

/// `new \DateTime()`, and how `SIMPLE_DATE` shows it.
fn date() -> (Value, String) {
    let now = DateTimeImmutable::now();
    let text = now.format(PsrLogMessageProcessor::SIMPLE_DATE);
    (DateTime::object(now), text)
}

/// `stream_context_create()`: a resource. php2rs-compatibility-tools has stream
/// resources only, which `gettype()` names the same.
fn resource() -> Value {
    Value::Resource(stream::fopen(b"php://memory", b"r").unwrap().unwrap())
}

#[rstest]
#[case::string(("foo".into(), "foo".to_owned()))]
#[case::numeric_string(("3".into(), "3".to_owned()))]
#[case::int((Value::Int(3), "3".to_owned()))]
#[case::null((Value::Null, String::new()))]
#[case::bool_true((Value::Bool(true), "1".to_owned()))]
#[case::bool_false((Value::Bool(false), String::new()))]
#[case::date(date())]
#[case::object((StdClass::object(PhpArray::new()), "[object stdClass]".to_owned()))]
#[case::empty_array((Value::Array(PhpArray::new()), "array[]".to_owned()))]
#[case::empty_array_again((Value::Array(PhpArray::new()), "array[]".to_owned()))]
#[case::list((Value::Array(PhpArray::list([1.into(), 2.into(), 3.into()])), "array[1,2,3]".to_owned()))]
#[case::map((Value::Array(array([("foo", "bar".into())])), r#"array{"foo":"bar"}"#.to_owned()))]
#[case::resource((resource(), "[resource]".to_owned()))]
#[case::level((Level::Info.object(), Level::Info.value().to_string()))]
fn testReplacement(#[case] pair: (Value, String)) {
    let (value, expected) = pair;
    let processor = PsrLogMessageProcessor::default();
    let message = process(&processor, "{foo}", array([("foo", value.clone())]));
    assert_eq!(message.message, expected);
    assert!(Value::Array(message.context).identical(&Value::Array(array([("foo", value)]))));
}

#[test]
fn testReplacementWithContextRemoval() {
    let processor = PsrLogMessageProcessor::new(None, true);
    let message = process(
        &processor,
        "{foo}",
        array([("foo", "bar".into()), ("lorem", "ipsum".into())]),
    );
    assert_eq!(message.message, "bar");
    assert!(
        Value::Array(message.context).identical(&Value::Array(array([("lorem", "ipsum".into())])))
    );
}

#[test]
fn testCustomDateFormat() {
    let format = "Y-m-d";
    let now = DateTimeImmutable::now();
    let date = DateTime::object(now.clone());
    let processor = PsrLogMessageProcessor::new(Some(format), false);
    let message = process(&processor, "{foo}", array([("foo", date.clone())]));
    assert_eq!(message.message, now.format(format));
    assert!(Value::Array(message.context).identical(&Value::Array(array([("foo", date)]))));
}

/// `StringableDate`: a date of another package with a string form of its
/// own, such as Carbon's.
#[derive(Debug)]
struct StringableDate {
    date: Value,
}

impl StringableDate {
    fn text(&self) -> String {
        let date = object::date_of(&self.date).unwrap();
        format!("custom {}", date.format("d/m/Y H:i"))
    }
}

impl PhpObject for StringableDate {
    fn class(&self) -> &'static str {
        "Monolog\\Processor\\StringableDate"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn internal_parent(&self) -> Option<&dyn PhpObject> {
        match &self.date {
            Value::Object(date) => Some(&**date),
            _ => None,
        }
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.text().into())
    }
}

/// `new JsonSerializableDateTimeImmutable(false)`, and its string.
fn monolog_date() -> (Value, String) {
    let date = JsonSerializableDateTimeImmutable::new(false, None);
    let text = date.to_string();
    (date.object(), text)
}

/// `new StringableDate('2026-11-11 10:32:50')`, and its string.
fn third_party_date() -> (Value, String) {
    let date = DateTimeImmutable::new("2026-11-11 10:32:50", None).unwrap();
    let date = StringableDate {
        date: DateTime::object(date),
    };
    let text = date.text();
    (Value::new_object(date), text)
}

#[rstest]
#[case::monolog(monolog_date())]
#[case::third_party(third_party_date())]
fn testCustomDateFormatAppliesToDatesWithToString(#[case] date: (Value, String)) {
    let format = "Y-m-d";
    let processor = PsrLogMessageProcessor::new(Some(format), false);
    let expected = object::date_of(&date.0)
        .or_else(|| JsonSerializableDateTimeImmutable::of(&date.0).map(|date| date.date().clone()))
        .unwrap()
        .format(format);
    let message = process(&processor, "{foo}", array([("foo", date.0)]));
    assert_eq!(expected, message.message);
}

#[rstest]
#[case::monolog(monolog_date())]
#[case::third_party(third_party_date())]
fn testDatesWithToStringUseItWithoutCustomDateFormat(#[case] date: (Value, String)) {
    let processor = PsrLogMessageProcessor::default();
    let message = process(&processor, "{foo}", array([("foo", date.0)]));
    assert_eq!(date.1, message.message);
}
