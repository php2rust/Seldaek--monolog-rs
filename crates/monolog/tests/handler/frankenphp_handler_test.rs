//! FrankenPhpHandlerTest.php at monolog/monolog e371dd28.
//! `frankenphp_log()` is a test `FrankenPhpLog` that keeps its calls; the
//! mocked `getDefaultFormatter()` is a formatter set on the handler. The
//! mock of `writeFrankenPhpLog()` saw the whole formatted array; the
//! `FrankenPhpLog` sees it after the handler drops `message`, `level` and
//! `datetime`.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/FrankenPhpHandlerTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_seldaek_monolog::formatter::{FormatterInterface, NormalizerFormatter};
use php2rs_seldaek_monolog::handler::{
    FRANKENPHP_LOG_LEVEL_DEBUG, FRANKENPHP_LOG_LEVEL_ERROR, FRANKENPHP_LOG_LEVEL_INFO,
    FRANKENPHP_LOG_LEVEL_WARN, FormattableHandlerInterface, FrankenPhpHandler, FrankenPhpLog,
    HandlerInterface,
};
use php2rs_seldaek_monolog::{Level, LogRecord};
use rstest::rstest;

use crate::support::{Record, array};

/// `frankenphp_log()`: keeps its calls.
#[derive(Debug, Default, Clone)]
struct RecordingLog {
    calls: Arc<Mutex<Vec<(String, i64, PhpArray)>>>,
}

impl FrankenPhpLog for RecordingLog {
    fn log(&self, message: &str, level: i64, context: &PhpArray) {
        self.calls
            .lock()
            .unwrap()
            .push((message.to_owned(), level, context.clone()));
    }
}

/// The formatter mock: `format()` answers a fixed value.
#[derive(Debug)]
struct FixedFormatter(Value);

impl FormatterInterface for FixedFormatter {
    fn format(&self, _record: &LogRecord) -> Result<Value, Thrown> {
        Ok(self.0.clone())
    }

    fn format_batch(&self, _records: &[LogRecord]) -> Result<Value, Thrown> {
        Ok(Value::Null)
    }
}

fn handler(log: &RecordingLog) -> FrankenPhpHandler {
    FrankenPhpHandler::new(Some(Box::new(log.clone())), Level::Debug, true).unwrap()
}

#[test]
fn testConstructorThrowsWhenFrankenPhpIsNotAvailable() {
    let error = FrankenPhpHandler::new(None, Level::Debug, true).unwrap_err();
    assert_eq!(error.class, "Monolog\\Handler\\MissingExtensionException");
}

#[test]
fn testGetDefaultFormatterReturnsNormalizerFormatter() {
    let formatter = handler(&RecordingLog::default()).get_formatter().unwrap();
    assert!(
        formatter
            .as_any()
            .and_then(<dyn Any>::downcast_ref::<NormalizerFormatter>)
            .is_some()
    );
}

#[test]
fn testWrite() {
    let record = Record {
        level: Level::Warning,
        message: "test message",
        context: array([("foo", "bar".into())]),
        ..Record::default()
    }
    .build();
    let formatter_result = array([
        ("message", record.message.as_str().into()),
        ("context", Value::Array(array([("foo", "bar".into())]))),
        ("level", Value::Int(record.level.value())),
        ("level_name", record.level.get_name().into()),
        ("channel", "test".into()),
        ("datetime", "2024-01-01T00:00:00.000000+00:00".into()),
    ]);
    let log = RecordingLog::default();
    let handler = handler(&log);
    handler
        .set_formatter(Arc::new(FixedFormatter(Value::Array(formatter_result))))
        .unwrap();

    handler.handle(record).unwrap();

    let context = array([
        ("context", Value::Array(array([("foo", "bar".into())]))),
        ("level_name", "WARNING".into()),
        ("channel", "test".into()),
    ]);
    assert_eq!(
        log.calls.lock().unwrap().clone(),
        vec![(
            "test message".to_owned(),
            FRANKENPHP_LOG_LEVEL_WARN,
            context
        )]
    );
}

#[rstest]
#[case::debug(Level::Debug, FRANKENPHP_LOG_LEVEL_DEBUG)]
#[case::info(Level::Info, FRANKENPHP_LOG_LEVEL_INFO)]
#[case::notice(Level::Notice, 1)]
#[case::warning(Level::Warning, FRANKENPHP_LOG_LEVEL_WARN)]
#[case::error(Level::Error, FRANKENPHP_LOG_LEVEL_ERROR)]
#[case::critical(Level::Critical, 9)]
#[case::alert(Level::Alert, 10)]
#[case::emergency(Level::Emergency, 12)]
fn testToFrankenPhpLevel(#[case] level: Level, #[case] expected: i64) {
    assert_eq!(FrankenPhpHandler::to_frankenphp_level(level), expected);
}
