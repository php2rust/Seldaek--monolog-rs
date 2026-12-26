//! PsrHandlerTest.php at monolog/monolog e371dd28. The PHPUnit mock of
//! `Psr\Log\NullLogger` is a logger that keeps its calls.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/PsrHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_php_fig_log::{Context, LogLevel, LoggerInterface, context};
use php2rs_seldaek_monolog::formatter::LineFormatter;
use php2rs_seldaek_monolog::handler::{FormattableHandlerInterface, HandlerInterface, PsrHandler};
use php2rs_seldaek_monolog::{Level, LogRecord};
use rstest::rstest;

use crate::support::{Record, array, record_with};

/// The mock: the `log()` calls it got.
#[derive(Default)]
struct MockLogger {
    calls: Mutex<Vec<(LogLevel, String, Context)>>,
}

impl LoggerInterface for MockLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.calls
            .lock()
            .unwrap()
            .push((level, message.to_owned(), context));
    }
}

fn values(array: &PhpArray) -> Context {
    context(array.iter().map(|(key, value)| {
        (
            String::from_utf8_lossy(&key.bytes()).into_owned(),
            value.clone(),
        )
    }))
}

#[rstest]
#[case::debug(LogLevel::Debug, Level::Debug)]
#[case::info(LogLevel::Info, Level::Info)]
#[case::notice(LogLevel::Notice, Level::Notice)]
#[case::warning(LogLevel::Warning, Level::Warning)]
#[case::error(LogLevel::Error, Level::Error)]
#[case::critical(LogLevel::Critical, Level::Critical)]
#[case::alert(LogLevel::Alert, Level::Alert)]
#[case::emergency(LogLevel::Emergency, Level::Emergency)]
fn testHandlesAllLevels(#[case] level_name: LogLevel, #[case] level: Level) {
    let message = format!("Hello, world! {}", level.value());
    let context = array([("foo", "bar".into()), ("level", level.value().into())]);
    let psr_logger = Arc::new(MockLogger::default());
    let handler = PsrHandler::new(psr_logger.clone(), Level::Debug, true, false).unwrap();
    let mut record = record_with(level, &message);
    record.context = context.clone();
    handler.handle(record).unwrap();
    assert_eq!(
        vec![(level_name, message, values(&context))],
        *psr_logger.calls.lock().unwrap()
    );
}

fn error_record(context: PhpArray, extra: PhpArray) -> LogRecord {
    Record {
        level: Level::Error,
        message: "Hello, world!",
        context,
        extra,
        ..Record::default()
    }
    .build()
}

#[test]
fn testFormatter() {
    let context = array([("foo", "bar".into())]);
    let psr_logger = Arc::new(MockLogger::default());
    let handler = PsrHandler::new(psr_logger.clone(), Level::Debug, true, false).unwrap();
    handler
        .set_formatter(Arc::new(LineFormatter::new(Some("dummy"), None)))
        .unwrap();
    handler
        .handle(error_record(context.clone(), PhpArray::new()))
        .unwrap();
    assert_eq!(
        vec![(LogLevel::Error, "dummy".to_owned(), values(&context))],
        *psr_logger.calls.lock().unwrap()
    );
}

#[test]
fn testIncludeExtra() {
    let psr_logger = Arc::new(MockLogger::default());
    let handler = PsrHandler::new(psr_logger.clone(), Level::Debug, true, true).unwrap();
    handler
        .handle(error_record(
            array([("foo", "bar".into())]),
            array([("baz", "boo".into())]),
        ))
        .unwrap();
    assert_eq!(
        vec![(
            LogLevel::Error,
            "Hello, world!".to_owned(),
            context([("baz", Value::from("boo")), ("foo", Value::from("bar"))]),
        )],
        *psr_logger.calls.lock().unwrap()
    );
}
