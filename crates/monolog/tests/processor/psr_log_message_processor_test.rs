//! PsrLogMessageProcessorTest.php at monolog/monolog d7059e4c. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/PsrLogMessageProcessorTest.php

use monolog::Level;
use monolog::processor::{ProcessorInterface, PsrLogMessageProcessor};
use php_date::DateTimeImmutable;
use php_date::object::DateTime;
use php_value::object::StdClass;
use php_value::{PhpArray, Value, stream};
use rstest::rstest;

use crate::support::{Record, array};

/// `$this->getRecord(message: $message, context: $context)`, processed.
fn process(
    processor: &PsrLogMessageProcessor,
    message: &'static str,
    context: PhpArray,
) -> monolog::LogRecord {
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

/// `stream_context_create()`: a resource. php2rust-value has stream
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
