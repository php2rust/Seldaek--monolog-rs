//! FleepHookHandlerTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/FleepHookHandlerTest.php

use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::formatter::{FormatterInterface, LineFormatter};
use php2rs_seldaek_monolog::handler::{
    FleepHookHandler, FormattableHandlerInterface, SocketHandlerOptions,
};
use rstest::{fixture, rstest};

use crate::support::get_record;

/// `TOKEN`.
const TOKEN: &str = "123abc";

/// `setUp()`.
#[fixture]
fn handler() -> FleepHookHandler {
    FleepHookHandler::new(TOKEN, SocketHandlerOptions::default()).unwrap()
}

#[rstest]
fn testConstructorSetsExpectedDefaults(handler: FleepHookHandler) {
    assert_eq!(
        (Level::Debug, true),
        (
            handler.handler().get_level(),
            handler.handler().get_bubble()
        )
    );
}

#[rstest]
fn testHandlerUsesLineFormatterWhichIgnoresEmptyArrays(handler: FleepHookHandler) {
    let record = get_record(Level::Debug, "msg");
    let mut expected_formatter = LineFormatter::new(None, None);
    expected_formatter.allow_inline_line_breaks(true);
    expected_formatter.ignore_empty_context_and_extra(true);
    let expected = expected_formatter.format(&record).unwrap();
    let actual = handler.get_formatter().unwrap().format(&record).unwrap();
    assert_eq!(expected, actual);
}

#[rstest]
fn testConnectionStringisConstructedCorrectly(handler: FleepHookHandler) {
    assert_eq!(
        "ssl://fleep.io:443",
        handler.socket().get_connection_string()
    );
}
