//! SyslogUdpHandlerTest.php at monolog/monolog d7059e4c.
//!
//! PHPUnit mocks `UdpSocket::write()`; here a socket records each
//! write. The tests that read the protected `$socket` and `$maxLength`
//! with reflection use `udp_socket().max_length()`.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/SyslogUdpHandlerTest.php

use std::process;
use std::sync::{Arc, Mutex};

use monolog::formatter::ChromePHPFormatter;
use monolog::handler::abstract_syslog_handler::Facility;
use monolog::handler::syslog_udp::{SyslogSocket, UdpSocket};
use monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, SyslogUdpHandler, SyslogUdpOptions,
};
use monolog::{Level, LogRecord};
use php_value::Thrown;

use crate::support::{IdentityFormatter, Record, date};

/// A socket that records each `write($line, $header)`.
#[derive(Debug, Default)]
struct RecordingSocket {
    writes: Mutex<Vec<(String, String)>>,
}

impl SyslogSocket for RecordingSocket {
    fn write(&self, line: &[u8], header: &[u8]) -> Result<(), Thrown> {
        self.writes.lock().unwrap().push((
            String::from_utf8_lossy(line).into_owned(),
            String::from_utf8_lossy(header).into_owned(),
        ));
        Ok(())
    }

    fn close(&self) {}
}

fn authpriv(rfc: i64, max_length: Option<usize>) -> SyslogUdpHandler {
    SyslogUdpHandler::new(
        "127.0.0.1",
        SyslogUdpOptions {
            facility: Facility::from("authpriv"),
            rfc,
            max_length,
            ..SyslogUdpOptions::default()
        },
    )
    .unwrap()
}

/// `getRecordWithMessage($msg)`.
fn get_record_with_message(message: &'static str) -> LogRecord {
    Record {
        message,
        level: Level::Warning,
        channel: "lol",
        datetime: Some(date("2014-01-07 12:34:56")),
        ..Record::default()
    }
    .build()
}

fn hostname() -> String {
    gethostname::gethostname().to_string_lossy().into_owned()
}

fn written(handler: &SyslogUdpHandler, message: &'static str) -> Vec<(String, String)> {
    let socket = Arc::new(RecordingSocket::default());
    handler.set_socket(socket.clone());
    handler.handle(get_record_with_message(message)).unwrap();
    socket.writes.lock().unwrap().clone()
}

fn expected(lines: &[&str], header: &str) -> Vec<(String, String)> {
    lines
        .iter()
        .map(|line| ((*line).to_owned(), header.to_owned()))
        .collect()
}

#[test]
fn testWeValidateFacilities() {
    let thrown = SyslogUdpHandler::new(
        "ip",
        SyslogUdpOptions {
            facility: Facility::from("invalidFacility"),
            ..SyslogUdpOptions::default()
        },
    )
    .unwrap_err();
    assert_eq!("UnexpectedValueException", thrown.class);
}

#[test]
fn testWeSplitIntoLines() {
    let handler = authpriv(SyslogUdpHandler::RFC5424, None);
    handler.set_formatter(Arc::new(ChromePHPFormatter)).unwrap();
    let header = format!(
        "<84>1 2014-01-07T12:34:56+00:00 {} php {} - - ",
        hostname(),
        process::id()
    );
    assert_eq!(
        expected(&["lol", "hej", "lol", "unknown", "warn"], &header),
        written(&handler, "hej\nlol")
    );
}

#[test]
fn testSplitWorksOnEmptyMsg() {
    let handler = authpriv(SyslogUdpHandler::RFC5424, None);
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    assert_eq!(Vec::<(String, String)>::new(), written(&handler, ""));
}

#[test]
fn testRfc() {
    let handler = authpriv(SyslogUdpHandler::RFC3164, None);
    handler.set_formatter(Arc::new(ChromePHPFormatter)).unwrap();
    let header = format!(
        "<84>Jan 07 12:34:56 {} php[{}]: ",
        hostname(),
        process::id()
    );
    assert_eq!(
        expected(&["lol", "hej", "lol", "unknown", "warn"], &header),
        written(&handler, "hej\nlol")
    );
}

#[test]
fn testMaxLengthIsPassedToTheSocket() {
    let handler = authpriv(SyslogUdpHandler::RFC5424, Some(1024));
    assert_eq!(1024, handler.udp_socket().max_length());
}

#[test]
fn testMaxLengthDefaultsToUdpSocketsOwnDefaultWhenNotSpecified() {
    let handler = authpriv(SyslogUdpHandler::RFC5424, None);
    assert_eq!(
        UdpSocket::DATAGRAM_MAX_LENGTH,
        handler.udp_socket().max_length()
    );
}
