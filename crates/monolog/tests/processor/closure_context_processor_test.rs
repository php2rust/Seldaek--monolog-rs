//! ClosureContextProcessorTest.php at monolog/monolog d7059e4c. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/ClosureContextProcessorTest.php

use monolog::processor::{ClosureContextProcessor, ProcessorInterface};
use monolog::throwable::ThrowableObject;
use php_value::object::{Closure, StdClass};
use php_value::{PhpArray, Thrown, Value};
use rstest::rstest;

use crate::support::{Record, array};

/// `$this->getRecord(context: $context)`, processed.
fn process(context: PhpArray) -> PhpArray {
    ClosureContextProcessor
        .process(
            Record {
                context,
                ..Record::default()
            }
            .build(),
        )
        .unwrap()
        .context
}

/// `fn () => $value`.
fn returning(value: Value) -> Value {
    Closure::object(move |_| value.clone())
}

#[test]
fn testReplace() {
    let context = array([("obj", StdClass::object(PhpArray::new()))]);
    let record = process(PhpArray::list([returning(Value::Array(context.clone()))]));
    assert!(Value::Array(record).identical(&Value::Array(context)));
}

#[rstest]
#[case::list(PhpArray::list(["foo".into()]))]
#[case::map(array([("foo", "bar".into())]))]
#[case::two(PhpArray::list(["foo".into(), "bar".into()]))]
#[case::closure_second(PhpArray::list(["foo".into(), returning("bar".into())]))]
#[case::closure_first(PhpArray::list([returning("foo".into()), "bar".into()]))]
#[case::closure_by_name(array([("foo", returning("bar".into()))]))]
fn testSkip(#[case] context: PhpArray) {
    let record = process(context.clone());
    assert!(Value::Array(record).identical(&Value::Array(context)));
}

#[test]
fn testClosureReturnsNotArray() {
    let object = StdClass::object(PhpArray::new());
    let record = process(PhpArray::list([returning(object.clone())]));
    assert!(Value::Array(record).identical(&Value::Array(PhpArray::list([object]))));
}

#[test]
fn testClosureThrows() {
    let exception = Thrown::new("Exception", "For test.", 0);
    let closure = Closure::throwing_object(move |_| Err(exception.clone()));
    let record = process(PhpArray::list([closure]));
    let keys: Vec<_> = record.keys().map(|key| key.bytes().into_owned()).collect();
    assert_eq!(
        keys,
        [
            b"error_on_context_generation".to_vec(),
            b"exception".to_vec()
        ]
    );
    assert_eq!(
        record
            .get(&"error_on_context_generation".into())
            .and_then(Value::to_php_string),
        Some("For test.".into())
    );
    let thrown = record
        .get(&"exception".into())
        .and_then(ThrowableObject::of)
        .map(|e| (e.class().to_owned(), e.message()));
    assert_eq!(
        thrown,
        Some(("Exception".to_owned(), "For test.".to_owned()))
    );
}

/// The exception in the context is the thrown object.
#[test]
fn exception_is_the_thrown_object() {
    let exception = ThrowableObject::new(Thrown::new("LogicException", "For test.", 2)).object();
    let Value::Object(object) = exception.clone() else {
        panic!("an exception is an object");
    };
    let closure = Closure::throwing_object(move |_| Err(Thrown::from_object(object.clone())));
    let record = process(PhpArray::list([closure]));
    assert!(
        record
            .get(&"exception".into())
            .unwrap()
            .identical(&exception)
    );
}
