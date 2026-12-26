//! FallbackGroupHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/FallbackGroupHandlerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{
    FallbackGroupHandler, HandlerInterface, ProcessableHandlerInterface,
};

use super::exception_test_handler::ExceptionTestHandler;
use crate::support::{extra, extra_processor, get_record, record, test_handler, test_handler_at};

#[test]
fn testHandle() {
    let (one, two) = (test_handler(), test_handler());
    let handler = FallbackGroupHandler::new(vec![one.clone(), two.clone()], true);
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    assert_eq!(one.get_records().len(), 2);
    assert_eq!(two.get_records().len(), 0);
}

#[test]
fn testHandleExceptionThrown() {
    let one = php2rs_seldaek_monolog::shared(ExceptionTestHandler::default());
    let two = test_handler();
    let handler = FallbackGroupHandler::new(vec![one.clone(), two.clone()], true);
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    assert_eq!(one.get_records().len(), 0);
    assert_eq!(two.get_records().len(), 2);
}

#[test]
fn testHandleBatch() {
    let (one, two) = (test_handler(), test_handler());
    let handler = FallbackGroupHandler::new(vec![one.clone(), two.clone()], true);
    handler
        .handle_batch(vec![
            get_record(Level::Debug, "test"),
            get_record(Level::Info, "test"),
        ])
        .unwrap();
    assert_eq!(one.get_records().len(), 2);
    assert_eq!(two.get_records().len(), 0);
}

#[test]
fn testHandleBatchExceptionThrown() {
    let one = php2rs_seldaek_monolog::shared(ExceptionTestHandler::default());
    let two = test_handler();
    let handler = FallbackGroupHandler::new(vec![one.clone(), two.clone()], true);
    handler
        .handle_batch(vec![
            get_record(Level::Debug, "test"),
            get_record(Level::Info, "test"),
        ])
        .unwrap();
    assert_eq!(one.get_records().len(), 0);
    assert_eq!(two.get_records().len(), 2);
}

#[test]
fn testIsHandling() {
    let handler = FallbackGroupHandler::new(
        vec![
            test_handler_at(Level::Error),
            test_handler_at(Level::Warning),
        ],
        true,
    );
    assert!(handler.is_handling(&get_record(Level::Error, "test")));
    assert!(handler.is_handling(&get_record(Level::Warning, "test")));
    assert!(!handler.is_handling(&get_record(Level::Debug, "test")));
}

#[test]
fn testHandleUsesProcessors() {
    let test = test_handler();
    let handler = FallbackGroupHandler::new(vec![test.clone()], true);
    handler.push_processor(extra_processor("foo", Value::Bool(true)));
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(extra(&test.get_records()[0], "foo").identical(&Value::Bool(true)));
}

#[test]
fn testHandleBatchUsesProcessors() {
    let one = php2rs_seldaek_monolog::shared(ExceptionTestHandler::default());
    let two = test_handler();
    let handler = FallbackGroupHandler::new(vec![one.clone(), two.clone()], true);
    handler.push_processor(extra_processor("foo", Value::Bool(true)));
    handler.push_processor(extra_processor("foo2", Value::Bool(true)));
    handler
        .handle_batch(vec![
            get_record(Level::Debug, "test"),
            get_record(Level::Info, "test"),
        ])
        .unwrap();
    assert_eq!(one.get_records().len(), 0);
    assert!(two.has_records(Level::Debug).unwrap());
    assert!(two.has_records(Level::Info).unwrap());
    let records = two.get_records();
    assert_eq!(records.len(), 2);
    for key in ["foo", "foo2"] {
        assert!(
            records
                .iter()
                .all(|r| extra(r, key).identical(&Value::Bool(true)))
        );
    }
}

#[test]
fn testProcessorsDoNotInterfereBetweenHandlers() {
    let t1 = php2rs_seldaek_monolog::shared(ExceptionTestHandler::default());
    let t2 = test_handler();
    let handler = FallbackGroupHandler::new(vec![t1.clone(), t2.clone()], true);
    t1.push_processor(extra_processor("foo", "bar".into()));
    handler.handle(record()).unwrap();
    assert!(
        Value::Array(t2.get_records()[0].extra.clone()).identical(&Value::Array(PhpArray::new()))
    );
}

#[test]
fn testProcessorsDoNotInterfereBetweenHandlersWithBatch() {
    let t1 = php2rs_seldaek_monolog::shared(ExceptionTestHandler::default());
    let t2 = test_handler();
    let handler = FallbackGroupHandler::new(vec![t1.clone(), t2.clone()], true);
    t1.push_processor(extra_processor("foo", "bar".into()));
    handler.handle_batch(vec![record()]).unwrap();
    assert!(
        Value::Array(t2.get_records()[0].extra.clone()).identical(&Value::Array(PhpArray::new()))
    );
}

#[test]
fn testFallbackHandlesRecordsBelowTheFirstHandlersLevel() {
    let fallback = test_handler();
    let handler =
        FallbackGroupHandler::new(vec![test_handler_at(Level::Error), fallback.clone()], true);
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert!(fallback.has_records(Level::Warning).unwrap());
}

#[test]
fn testBatchForwardsOnlyTheRecordsSkippedByTheFirstHandler() {
    let (primary, fallback) = (test_handler_at(Level::Error), test_handler());
    let handler = FallbackGroupHandler::new(vec![primary.clone(), fallback.clone()], true);
    handler
        .handle_batch(vec![
            get_record(Level::Error, "test"),
            get_record(Level::Warning, "test"),
        ])
        .unwrap();
    assert_eq!(
        (true, true, false),
        (
            primary.has_records(Level::Error).unwrap(),
            fallback.has_records(Level::Warning).unwrap(),
            fallback.has_records(Level::Error).unwrap()
        )
    );
}
