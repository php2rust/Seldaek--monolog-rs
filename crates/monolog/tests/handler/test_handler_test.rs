//! TestHandlerTest.php at monolog/monolog e371dd28. Names and assertions
//! are PHPUnit's. PHP's magic methods (`hasErrorThatContains()`) are the
//! generic methods with the level.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/TestHandlerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{HandlerInterface, RecordAssertions, TestHandler};
use rstest::rstest;

use crate::support::{Record, array};

#[rstest]
#[case::emergency("Emergency", Level::Emergency)]
#[case::alert("Alert", Level::Alert)]
#[case::critical("Critical", Level::Critical)]
#[case::error("Error", Level::Error)]
#[case::warning("Warning", Level::Warning)]
#[case::info("Info", Level::Info)]
#[case::notice("Notice", Level::Notice)]
#[case::debug("Debug", Level::Debug)]
fn testHandler(#[case] method: &str, #[case] level: Level) {
    let handler = TestHandler::default();
    let message: &'static str = Box::leak(format!("test{method}").into_boxed_str());
    let record = Record {
        level,
        message,
        ..Record::default()
    }
    .build();
    let before = [
        handler.has_records(level).unwrap(),
        handler.has_record(message, level),
        handler.has_record_that_contains("test", level),
        handler.has_record_that_passes(|_, _| true, level),
        handler
            .has_record_that_matches("/test\\w+/", level)
            .unwrap(),
    ];
    assert_eq!(before, [false; 5]);
    handler.handle(record.clone()).unwrap();
    let after = [
        !handler.has_record("bar", level),
        handler.has_records(level).unwrap(),
        handler.has_record(message, level),
        handler.has_record_that_contains("test", level),
        handler.has_record_that_passes(|_, _| true, level),
        handler
            .has_record_that_matches("/test\\w+/", level)
            .unwrap(),
    ];
    assert_eq!(after, [true; 6]);
    let mut records = handler.get_records();
    records[0].formatted = Value::Null;
    assert_eq!(vec![record], records);
}

#[test]
fn testHandlerAssertEmptyContext() {
    let handler = TestHandler::default();
    let record = Record::default().build();
    let empty = RecordAssertions::MessageAndContext("test".to_owned(), PhpArray::new());
    let foo =
        RecordAssertions::MessageAndContext("test".to_owned(), array([("foo", "bar".into())]));
    assert!(!handler.has_record(empty.clone(), Level::Warning));
    handler.handle(record).unwrap();
    assert_eq!(
        (true, false),
        (
            handler.has_record(empty, Level::Warning),
            handler.has_record(foo, Level::Warning)
        )
    );
}

#[test]
fn testHandlerAssertNonEmptyContext() {
    let handler = TestHandler::default();
    let record = Record {
        context: array([("foo", "bar".into())]),
        ..Record::default()
    }
    .build();
    let empty = RecordAssertions::MessageAndContext("test".to_owned(), PhpArray::new());
    let foo =
        RecordAssertions::MessageAndContext("test".to_owned(), array([("foo", "bar".into())]));
    assert!(!handler.has_record(foo.clone(), Level::Warning));
    handler.handle(record).unwrap();
    assert_eq!(
        (true, false),
        (
            handler.has_record(foo, Level::Warning),
            handler.has_record(empty, Level::Warning)
        )
    );
}
