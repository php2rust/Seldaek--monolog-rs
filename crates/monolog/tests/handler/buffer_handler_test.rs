//! BufferHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/BufferHandlerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{
    BufferHandler, BufferHandlerOptions, HandlerInterface, ProcessableHandlerInterface,
};

use crate::support::{extra, extra_processor, get_record, test_handler};

#[test]
fn testHandleBuffers() {
    let test = test_handler();
    let handler = BufferHandler::new(test.clone());
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    assert!(!test.has_records(Level::Debug).unwrap());
    assert!(!test.has_records(Level::Info).unwrap());
    handler.close().unwrap();
    assert!(test.has_records(Level::Info).unwrap());
    assert_eq!(test.get_records().len(), 2);
}

/// PHP checks this at the end of the request; here the buffer is flushed
/// when the handler is dropped.
#[test]
fn testPropagatesRecordsAtEndOfRequest() {
    let test = test_handler();
    let handler = BufferHandler::new(test.clone());
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    drop(handler);
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(test.has_records(Level::Debug).unwrap());
}

#[test]
fn testHandleBufferLimit() {
    let test = test_handler();
    let handler = BufferHandler::with_options(
        test.clone(),
        BufferHandlerOptions {
            buffer_limit: 2,
            ..BufferHandlerOptions::default()
        },
    );
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    handler.close().unwrap();
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(test.has_records(Level::Info).unwrap());
    assert!(!test.has_records(Level::Debug).unwrap());
}

#[test]
fn testHandleBufferLimitWithFlushOnOverflow() {
    let test = test_handler();
    let handler = BufferHandler::with_options(
        test.clone(),
        BufferHandlerOptions {
            buffer_limit: 3,
            level: Level::Debug,
            bubble: true,
            flush_on_overflow: true,
        },
    );
    for _ in 0..3 {
        handler.handle(get_record(Level::Debug, "test")).unwrap();
    }
    assert!(!test.has_records(Level::Debug).unwrap());
    assert_eq!(test.get_records().len(), 0);

    handler.handle(get_record(Level::Info, "test")).unwrap();
    assert!(test.has_records(Level::Debug).unwrap());
    assert_eq!(test.get_records().len(), 3);

    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert_eq!(test.get_records().len(), 3);

    handler.close().unwrap();
    assert_eq!(test.get_records().len(), 5);
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(test.has_records(Level::Info).unwrap());
}

#[test]
fn testHandleLevel() {
    let test = test_handler();
    let handler = BufferHandler::with_level(test.clone(), 0, Level::Info).unwrap();
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.close().unwrap();
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(test.has_records(Level::Info).unwrap());
    assert!(!test.has_records(Level::Debug).unwrap());
}

#[test]
fn testFlush() {
    let test = test_handler();
    let handler = BufferHandler::new(test.clone());
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.flush().unwrap();
    assert!(test.has_records(Level::Info).unwrap());
    assert!(test.has_records(Level::Debug).unwrap());
    assert!(!test.has_records(Level::Warning).unwrap());
}

#[test]
fn testHandleUsesProcessors() {
    let test = test_handler();
    let handler = BufferHandler::new(test.clone());
    handler.push_processor(extra_processor("foo", Value::Bool(true)));
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    handler.flush().unwrap();
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(extra(&test.get_records()[0], "foo").identical(&Value::Bool(true)));
}

#[test]
fn testSetHandler() {
    let original = test_handler();
    let handler = BufferHandler::new(original.clone());
    handler.handle(get_record(Level::Info, "test")).unwrap();
    let new = test_handler();
    handler.set_handler(new.clone());
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.close().unwrap();
    assert!(!original.has_records(Level::Info).unwrap());
    assert!(!original.has_records(Level::Debug).unwrap());
    assert!(new.has_records(Level::Info).unwrap());
    assert!(new.has_records(Level::Debug).unwrap());
    assert_eq!(new.get_records().len(), 2);
}
