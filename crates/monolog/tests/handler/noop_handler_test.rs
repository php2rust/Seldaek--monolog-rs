//! NoopHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/NoopHandlerTest.php

use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{HandlerInterface, NoopHandler};
use rstest::rstest;

use crate::support::get_record;

#[rstest]
fn testIsHandling(
    #[values(
        Level::Debug,
        Level::Info,
        Level::Notice,
        Level::Warning,
        Level::Error,
        Level::Critical,
        Level::Alert,
        Level::Emergency
    )]
    level: Level,
) {
    assert!(NoopHandler.is_handling(&get_record(level, "test")));
}

#[rstest]
fn testHandle(
    #[values(
        Level::Debug,
        Level::Info,
        Level::Notice,
        Level::Warning,
        Level::Error,
        Level::Critical,
        Level::Alert,
        Level::Emergency
    )]
    level: Level,
) {
    assert!(!NoopHandler.handle(get_record(level, "test")).unwrap());
}
