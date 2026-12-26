//! ErrorLogHandlerTest.php at monolog/monolog e371dd28. The test's
//! `error_log()` (`$GLOBALS['error_log']`) is a writer that keeps its
//! calls.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/ErrorLogHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::formatter::LineFormatter;
use php2rs_seldaek_monolog::handler::{
    ErrorLogHandler, ErrorLogWriter, FormattableHandlerInterface, HandlerInterface,
};

use crate::support::get_record;

type Calls = Arc<Mutex<Vec<(String, i64)>>>;

/// `$GLOBALS['error_log']`, and the `error_log()` that fills it.
fn error_log() -> (Calls, ErrorLogWriter) {
    let calls = Calls::default();
    let kept = calls.clone();
    let writer: ErrorLogWriter = Arc::new(move |message: &[u8], message_type: i64| {
        kept.lock()
            .unwrap()
            .push((String::from_utf8_lossy(message).into_owned(), message_type));
    });
    (calls, writer)
}

#[test]
fn testShouldNotAcceptAnInvalidTypeOnConstructor() {
    let thrown = ErrorLogHandler::new(42, Level::Debug, true, false).unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException",
            "The given message type \"42\" is not supported".to_owned()
        ),
        (
            thrown.class.as_str(),
            thrown.message.to_string_lossy().into_owned()
        )
    );
}

/// `assertStringMatchesFormat('[%s] test.ERROR: Foo', $line)`.
fn matches_date_line(line: &str) -> bool {
    line.starts_with('[') && line.ends_with("] test.ERROR: Foo") && line.len() > 18
}

#[test]
fn testShouldLogMessagesUsingErrorLogFunction() {
    let (calls, writer) = error_log();
    let r#type = ErrorLogHandler::OPERATING_SYSTEM;
    let handler =
        ErrorLogHandler::with_writer(r#type, Level::Debug, true, false, writer.clone()).unwrap();
    let mut formatter = LineFormatter::new(
        Some("%channel%.%level_name%: %message% %context% %extra%"),
        None,
    );
    formatter.allow_inline_line_breaks(true);
    handler.set_formatter(Arc::new(formatter)).unwrap();
    handler
        .handle(get_record(Level::Error, "Foo\nBar\r\n\r\nBaz"))
        .unwrap();

    let handler = ErrorLogHandler::with_writer(r#type, Level::Debug, true, true, writer).unwrap();
    let mut formatter = LineFormatter::new(None, None);
    formatter.allow_inline_line_breaks(true);
    handler.set_formatter(Arc::new(formatter)).unwrap();
    handler
        .handle(get_record(Level::Error, "Foo\nBar\r\n\r\nBaz"))
        .unwrap();

    let calls = calls.lock().unwrap().clone();
    assert_eq!(
        (
            ("test.ERROR: Foo\nBar\r\n\r\nBaz [] []".to_owned(), r#type),
            (true, r#type),
            ("Bar".to_owned(), r#type),
            ("Baz [] []".to_owned(), r#type),
        ),
        (
            calls[0].clone(),
            (matches_date_line(&calls[1].0), calls[1].1),
            calls[2].clone(),
            calls[3].clone(),
        )
    );
}
