//! SyslogHandlerTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/SyslogHandlerTest.php

use php2rs_compatibility_tools::value;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::SyslogHandler;
use php2rs_seldaek_monolog::handler::abstract_syslog_handler::LOG_USER;
use php2rs_seldaek_monolog::handler::syslog_handler::LOG_PERROR;
use rstest::rstest;

#[rstest]
#[case::ident_only(SyslogHandler::new("test"))]
#[case::int_facility(SyslogHandler::with_options("test", LOG_USER, Level::Debug, true, 1))]
#[case::name_facility(SyslogHandler::with_options("test", "user", Level::Debug, true, 1))]
#[case::logopts(SyslogHandler::with_options("test", LOG_USER, Level::Debug, true, LOG_PERROR))]
fn testConstruct(#[case] handler: Result<SyslogHandler, value::Thrown>) {
    assert!(handler.is_ok());
}

#[test]
fn testConstructInvalidFacility() {
    let thrown = SyslogHandler::with_options("test", "unknown", Level::Debug, true, 1).unwrap_err();
    assert_eq!("UnexpectedValueException", thrown.class);
}
