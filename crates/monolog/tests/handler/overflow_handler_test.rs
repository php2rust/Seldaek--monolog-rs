//! OverflowHandlerTest.php at monolog/monolog d7059e4c. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/OverflowHandlerTest.php

use monolog::Level;
use monolog::handler::{HandlerInterface, OverflowHandler};

use crate::support::{get_record, record_with, test_handler};

#[test]
fn testNotPassingRecordsBeneathLogLevel() {
    let test = test_handler();
    let handler = OverflowHandler::new(test.clone(), [], Level::Info, true).unwrap();
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    assert!(!test.has_records(Level::Debug).unwrap());
}

#[test]
fn testPassThroughWithoutThreshold() {
    let test = test_handler();
    let handler = OverflowHandler::new(test.clone(), [], Level::Info, true).unwrap();
    handler.handle(get_record(Level::Info, "Info 1")).unwrap();
    handler.handle(get_record(Level::Info, "Info 2")).unwrap();
    handler
        .handle(get_record(Level::Warning, "Warning 1"))
        .unwrap();
    assert!(test.has_record_that_contains("Info 1", Level::Info));
    assert!(test.has_record_that_contains("Info 2", Level::Info));
    assert!(test.has_record_that_contains("Warning 1", Level::Warning));
}

#[test]
fn testHoldingMessagesBeneathThreshold() {
    let test = test_handler();
    let handler =
        OverflowHandler::new(test.clone(), [(Level::Info.value(), 3)], Level::Debug, true).unwrap();
    handler.handle(get_record(Level::Debug, "debug 1")).unwrap();
    handler.handle(get_record(Level::Debug, "debug 2")).unwrap();
    for i in 1..=3 {
        handler
            .handle(record_with(Level::Info, &format!("info {i}")))
            .unwrap();
    }
    assert!(test.has_record_that_contains("debug 1", Level::Debug));
    assert!(test.has_record_that_contains("debug 2", Level::Debug));
    assert!(!test.has_records(Level::Info).unwrap());

    handler.handle(get_record(Level::Info, "info 4")).unwrap();
    let missing: Vec<i32> = (1..=4)
        .filter(|i| !test.has_record_that_contains(&format!("info {i}"), Level::Info))
        .collect();
    assert_eq!(missing, Vec::<i32>::new());
}

#[test]
fn testCombinedThresholds() {
    let test = test_handler();
    let handler = OverflowHandler::new(
        test.clone(),
        [(Level::Info.value(), 5), (Level::Warning.value(), 10)],
        Level::Debug,
        true,
    )
    .unwrap();
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    for i in 1..=5 {
        handler
            .handle(record_with(Level::Info, &format!("info {i}")))
            .unwrap();
    }
    for i in 1..=10 {
        handler
            .handle(record_with(Level::Warning, &format!("warning {i}")))
            .unwrap();
    }
    assert_eq!(test.get_records().len(), 1);

    handler
        .handle(get_record(Level::Info, "info final"))
        .unwrap();
    assert_eq!(test.get_records().len(), 7);

    handler
        .handle(get_record(Level::Warning, "warning final"))
        .unwrap();
    assert_eq!(test.get_records().len(), 18);

    handler
        .handle(get_record(Level::Info, "Another info"))
        .unwrap();
    handler
        .handle(get_record(Level::Warning, "Anther warning"))
        .unwrap();
    assert_eq!(test.get_records().len(), 20);
}
