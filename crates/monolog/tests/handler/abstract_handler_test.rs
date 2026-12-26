//! AbstractHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's; the mocked abstract class is
//! [`AbstractHandler`] with a handler that counts `handle()` calls.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/AbstractHandlerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_seldaek_monolog::handler::{AbstractHandler, HandlerInterface};
use php2rs_seldaek_monolog::{Level, LogRecord};

use crate::support::{get_record, record};

#[test]
fn testConstructAndGetSet() {
    let handler = AbstractHandler::new(Level::Warning, false).unwrap();
    assert_eq!(
        (Level::Warning, false),
        (handler.get_level(), handler.get_bubble())
    );
    handler.set_level(Level::Error).unwrap();
    handler.set_bubble(true);
    assert_eq!(
        (Level::Error, true),
        (handler.get_level(), handler.get_bubble())
    );
}

#[derive(Default)]
struct CountingHandler(AtomicUsize);

impl HandlerInterface for CountingHandler {
    fn is_handling(&self, _: &LogRecord) -> bool {
        true
    }

    fn handle(&self, _: LogRecord) -> Result<bool, Thrown> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(false)
    }
}

#[test]
fn testHandleBatch() {
    let handler = CountingHandler::default();
    handler.handle_batch(vec![record(), record()]).unwrap();
    assert_eq!(2, handler.0.load(Ordering::SeqCst));
}

#[test]
fn testIsHandling() {
    let handler = AbstractHandler::new(Level::Warning, false).unwrap();
    assert_eq!(
        (true, false),
        (
            handler.is_handling(&record()),
            handler.is_handling(&get_record(Level::Debug, "test"))
        )
    );
}

#[test]
fn testHandlesPsrStyleLevels() {
    let handler = AbstractHandler::new("warning", false).unwrap();
    assert!(!handler.is_handling(&get_record(Level::Debug, "test")));
    handler.set_level("debug").unwrap();
    assert!(handler.is_handling(&get_record(Level::Debug, "test")));
}
