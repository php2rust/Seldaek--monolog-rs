//! NullHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/NullHandlerTest.php

use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{HandlerInterface, NullHandler};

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
