//! NullHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/NullHandlerTest.php

use monolog::Level;
use monolog::handler::{HandlerInterface, NullHandler};

use crate::support::{get_record, record};

#[test]
fn testHandle() {
    let handler = NullHandler::default();
    assert!(handler.handle(record()).unwrap());
}

#[test]
fn testHandleLowerLevelRecord() {
    let handler = NullHandler::new(Level::Warning).unwrap();
    assert!(!handler.handle(get_record(Level::Debug, "test")).unwrap());
}
