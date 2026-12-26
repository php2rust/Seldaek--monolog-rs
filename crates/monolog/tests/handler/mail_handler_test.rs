//! MailHandlerTest.php at monolog/monolog e371dd28. PHPUnit's partial
//! mock of the abstract class is a test handler that counts its
//! `send()` and `write()` calls, and the formatter mock counts its
//! `formatBatch()` calls.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/MailHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_seldaek_monolog::formatter::{FormatterInterface, LineFormatter};
use php2rs_seldaek_monolog::handler::mail_handler::{self, MailHandler};
use php2rs_seldaek_monolog::handler::{
    AbstractHandler, AbstractProcessingHandler, handle_processing,
};
use php2rs_seldaek_monolog::{Level, LogRecord};
use rstest::rstest;

use crate::support::{Record, get_multiple_records, get_record};

/// The partial mock: `send()` keeps its arguments, `write()` is
/// counted and then does what `MailHandler::write()` does.
#[derive(Debug, Default)]
struct MockMailHandler {
    base: AbstractHandler,
    sent: Mutex<Vec<(Vec<u8>, Vec<LogRecord>)>>,
    writes: Mutex<usize>,
    mock_write: bool,
}

impl MailHandler for MockMailHandler {
    fn send(&self, content: &[u8], records: &[LogRecord]) -> Result<(), Thrown> {
        self.sent
            .lock()
            .unwrap()
            .push((content.to_vec(), records.to_vec()));
        Ok(())
    }
}

impl AbstractProcessingHandler for MockMailHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        mail_handler::handle_batch(self, records)
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        *self.writes.lock().unwrap() += 1;
        if self.mock_write {
            return Ok(());
        }
        mail_handler::write(self, record)
    }
}

/// The formatter mock: counts `formatBatch()`, which answers `null`.
#[derive(Debug, Default)]
struct CountingFormatter {
    batches: Mutex<usize>,
}

impl FormatterInterface for CountingFormatter {
    fn format(&self, _record: &LogRecord) -> Result<Value, Thrown> {
        Ok(Value::Null)
    }

    fn format_batch(&self, _records: &[LogRecord]) -> Result<Value, Thrown> {
        *self.batches.lock().unwrap() += 1;
        Ok(Value::Null)
    }
}

#[rstest]
fn testHandleBatch() {
    let formatter = Arc::new(CountingFormatter::default());
    let handler = MockMailHandler {
        mock_write: true,
        ..MockMailHandler::default()
    };
    handler.set_formatter(formatter.clone()).unwrap();

    handler.handle_batch(get_multiple_records()).unwrap();

    assert_eq!(
        (1, 1, 0),
        (
            *formatter.batches.lock().unwrap(),
            handler.sent.lock().unwrap().len(),
            *handler.writes.lock().unwrap()
        )
    );
}

#[rstest]
fn testHandleBatchNotSendsMailIfMessagesAreBelowLevel() {
    let records = vec![
        get_record(Level::Debug, "debug message 1"),
        get_record(Level::Debug, "debug message 2"),
        get_record(Level::Info, "information"),
    ];
    let handler = MockMailHandler::default();
    handler.base.set_level(Level::Error).unwrap();

    handler.handle_batch(records).unwrap();

    assert!(handler.sent.lock().unwrap().is_empty());
}

#[rstest]
fn testHandle() {
    let handler = MockMailHandler::default();
    handler
        .set_formatter(Arc::new(LineFormatter::default()))
        .unwrap();

    let record = Record {
        message: "test handle",
        ..Record::default()
    }
    .build();
    let formatted = format!("[{}] test.WARNING: test handle [] []\n", record.datetime);

    handle_processing(&handler, record.clone()).unwrap();

    let sent = handler.sent.lock().unwrap();
    let mut expected = record;
    expected.formatted = formatted.as_str().into();
    assert_eq!(vec![(formatted.into_bytes(), vec![expected])], *sent);
}
