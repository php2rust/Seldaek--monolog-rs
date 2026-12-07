//! SyslogHandlerTest.php at monolog/monolog d7059e4c.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/SyslogHandlerTest.php

use monolog::Level;
use monolog::handler::SyslogHandler;
use monolog::handler::abstract_syslog_handler::LOG_USER;
use monolog::handler::syslog_handler::LOG_PERROR;
use rstest::rstest;

#[rstest]
#[case::ident_only(SyslogHandler::new("test"))]
#[case::int_facility(SyslogHandler::with_options("test", LOG_USER, Level::Debug, true, 1))]
#[case::name_facility(SyslogHandler::with_options("test", "user", Level::Debug, true, 1))]
#[case::logopts(SyslogHandler::with_options("test", LOG_USER, Level::Debug, true, LOG_PERROR))]
fn testConstruct(#[case] handler: Result<SyslogHandler, php_value::Thrown>) {
    assert!(handler.is_ok());
}

#[test]
fn testConstructInvalidFacility() {
    let thrown = SyslogHandler::with_options("test", "unknown", Level::Debug, true, 1).unwrap_err();
    assert_eq!("UnexpectedValueException", thrown.class);
}
