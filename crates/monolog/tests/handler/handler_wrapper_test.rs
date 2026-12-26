//! HandlerWrapperTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/HandlerWrapperTest.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_seldaek_monolog::handler::{HandlerInterface, HandlerWrapper};
use php2rs_seldaek_monolog::{LogRecord, shared};
use rstest::rstest;

use crate::support::{get_multiple_records, record};

/// `createMock(HandlerInterface::class)`: answers `result` and records
/// the calls.
#[derive(Debug)]
struct MockHandler {
    result: bool,
    calls: Mutex<Vec<(&'static str, Vec<String>)>>,
}

impl MockHandler {
    const fn new(result: bool) -> Self {
        Self {
            result,
            calls: Mutex::new(Vec::new()),
        }
    }

    fn call(&self, method: &'static str, records: &[&LogRecord]) {
        let messages = records.iter().map(|r| r.message.clone()).collect();
        self.calls.lock().unwrap().push((method, messages));
    }

    fn calls(&self) -> Vec<(&'static str, Vec<String>)> {
        self.calls.lock().unwrap().clone()
    }
}

impl HandlerInterface for MockHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.call("isHandling", &[record]);
        self.result
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        self.call("handle", &[&record]);
        Ok(self.result)
    }

    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        self.call("handleBatch", &records.iter().collect::<Vec<_>>());
        Ok(())
    }
}

#[rstest]
#[case::yes(true)]
#[case::no(false)]
fn testIsHandling(#[case] result: bool) {
    let handler = shared(MockHandler::new(result));
    let wrapper = HandlerWrapper::new(handler.clone());
    let record = record();
    assert_eq!(wrapper.is_handling(&record), result);
    assert_eq!(handler.calls(), [("isHandling", vec![record.message])]);
}

#[rstest]
#[case::yes(true)]
#[case::no(false)]
fn testHandle(#[case] result: bool) {
    let handler = shared(MockHandler::new(result));
    let wrapper = HandlerWrapper::new(handler.clone());
    let record = record();
    assert_eq!(wrapper.handle(record.clone()).unwrap(), result);
    assert_eq!(handler.calls(), [("handle", vec![record.message])]);
}

#[rstest]
#[case::yes(true)]
#[case::no(false)]
fn testHandleBatch(#[case] result: bool) {
    let handler = shared(MockHandler::new(result));
    let wrapper = HandlerWrapper::new(handler.clone());
    let records = get_multiple_records();
    let messages = records.iter().map(|r| r.message.clone()).collect();
    wrapper.handle_batch(records).unwrap();
    assert_eq!(handler.calls(), [("handleBatch", messages)]);
}
