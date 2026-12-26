//! ClosureContextProcessorTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/ClosureContextProcessorTest.php

use php2rs_compatibility_tools::value::object::{Closure, StdClass};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rs_seldaek_monolog::processor::{ClosureContextProcessor, ProcessorInterface};
use php2rs_seldaek_monolog::throwable::ThrowableObject;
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

/// `fn () => throw $exception`: a closure that throws, called through
/// `__invoke`.
#[derive(Debug)]
struct ThrowingClosure(Thrown);

impl PhpObject for ThrowingClosure {
    fn class(&self) -> &'static str {
        "Closure"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "__invoke").then(|| Err(self.0.clone()))
    }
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
    let record = process(PhpArray::list([Value::new_object(ThrowingClosure(
        exception,
    ))]));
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
