//! GroupHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/GroupHandlerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::handler::{
    GroupHandler, HandlerInterface, ProcessableHandlerInterface,
};
use php2rs_seldaek_monolog::{Level, SharedHandler};

use crate::support::{extra, extra_processor, get_record, record, test_handler, test_handler_at};

#[test]
fn testHandle() {
    let tests = [test_handler(), test_handler()];
    let handler = GroupHandler::new(
        tests.iter().map(|t| t.clone() as SharedHandler).collect(),
        true,
    );
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    for test in &tests {
        assert!(test.has_records(Level::Debug).unwrap());
        assert!(test.has_records(Level::Info).unwrap());
        assert_eq!(test.get_records().len(), 2);
    }
}

#[test]
fn testHandleBatch() {
    let tests = [test_handler(), test_handler()];
    let handler = GroupHandler::new(
        tests.iter().map(|t| t.clone() as SharedHandler).collect(),
        true,
    );
    handler
        .handle_batch(vec![
            get_record(Level::Debug, "test"),
            get_record(Level::Info, "test"),
        ])
        .unwrap();
    for test in &tests {
        assert!(test.has_records(Level::Debug).unwrap());
        assert!(test.has_records(Level::Info).unwrap());
        assert_eq!(test.get_records().len(), 2);
    }
}

#[test]
fn testIsHandling() {
    let handler = GroupHandler::new(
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
    let handler = GroupHandler::new(vec![test.clone()], true);
    handler.push_processor(extra_processor("foo", Value::Bool(true)));
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert!(test.has_records(Level::Warning).unwrap());
    let records = test.get_records();
    assert!(extra(&records[0], "foo").identical(&Value::Bool(true)));
}

#[test]
fn testHandleBatchUsesProcessors() {
    let tests = [test_handler(), test_handler()];
    let handler = GroupHandler::new(
        tests.iter().map(|t| t.clone() as SharedHandler).collect(),
        true,
    );
    handler.push_processor(extra_processor("foo", Value::Bool(true)));
    handler.push_processor(extra_processor("foo2", Value::Bool(true)));
    handler
        .handle_batch(vec![
            get_record(Level::Debug, "test"),
            get_record(Level::Info, "test"),
        ])
        .unwrap();
    for test in &tests {
        assert!(test.has_records(Level::Debug).unwrap());
        assert!(test.has_records(Level::Info).unwrap());
        let records = test.get_records();
        assert_eq!(records.len(), 2);
        for key in ["foo", "foo2"] {
            assert!(
                records
                    .iter()
                    .all(|r| extra(r, key).identical(&Value::Bool(true)))
            );
        }
    }
}

#[test]
fn testProcessorsDoNotInterfereBetweenHandlers() {
    let (t1, t2) = (test_handler(), test_handler());
    let handler = GroupHandler::new(vec![t1.clone(), t2.clone()], true);
    t1.push_processor(extra_processor("foo", "bar".into()));
    handler.handle(record()).unwrap();
    assert!(
        Value::Array(t2.get_records()[0].extra.clone()).identical(&Value::Array(PhpArray::new()))
    );
}

#[test]
fn testProcessorsDoNotInterfereBetweenHandlersWithBatch() {
    let (t1, t2) = (test_handler(), test_handler());
    let handler = GroupHandler::new(vec![t1.clone(), t2.clone()], true);
    t1.push_processor(extra_processor("foo", "bar".into()));
    handler.handle_batch(vec![record()]).unwrap();
    assert!(
        Value::Array(t2.get_records()[0].extra.clone()).identical(&Value::Array(PhpArray::new()))
    );
}
