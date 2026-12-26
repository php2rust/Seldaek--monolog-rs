//! `SqsHandler` has no upstream test. These follow `SqsHandler.php`: one
//! `sendMessage()` per record with the queue URL and the formatted
//! record, cut to 100 KB from 256 KB on; a record not formatted as a
//! string is an `InvalidArgumentException`.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_seldaek_monolog::formatter::FormatterInterface;
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, SqsClient, SqsHandler,
};
use php2rs_seldaek_monolog::{Level, LogRecord};
use rstest::rstest;

use crate::support::{IdentityFormatter, get_record, record_with};

/// The messages sent: queue URL and body.
type Sent = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// Records `sendMessage()` calls.
struct RecordingSqsClient(Sent);

impl SqsClient for RecordingSqsClient {
    fn send_message(&self, queue_url: &str, message_body: &[u8]) -> Result<(), Thrown> {
        self.0
            .lock()
            .unwrap()
            .push((queue_url.to_owned(), message_body.to_vec()));
        Ok(())
    }
}

/// A handler that formats records as their message, and what it sends.
fn handler() -> (SqsHandler, Sent) {
    let sent = Sent::default();
    let handler = SqsHandler::new(
        Box::new(RecordingSqsClient(sent.clone())),
        "https://sqs.example/queue",
    )
    .unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    (handler, sent)
}

#[rstest]
#[case::short(10, 10)]
#[case::below_the_limit(262_143, 262_143)]
#[case::at_the_limit(262_144, 102_400)]
fn sqs_sends_the_formatted_record(#[case] length: usize, #[case] sent_length: usize) {
    let (handler, sent) = handler();
    let message = "a".repeat(length);
    handler
        .handle(record_with(Level::Warning, &message))
        .unwrap();
    let sent = sent.lock().unwrap();
    assert_eq!(
        (sent.len(), sent[0].0.as_str(), sent[0].1.len()),
        (1, "https://sqs.example/queue", sent_length)
    );
}

/// Formats a record as an array.
#[derive(Debug)]
struct ArrayFormatter;

impl FormatterInterface for ArrayFormatter {
    fn format(&self, _record: &LogRecord) -> Result<Value, Thrown> {
        Ok(Value::Array(PhpArray::new()))
    }

    fn format_batch(&self, _records: &[LogRecord]) -> Result<Value, Thrown> {
        Ok(Value::Array(PhpArray::new()))
    }
}

#[rstest]
fn sqs_takes_only_string_records() {
    let (handler, sent) = handler();
    handler.set_formatter(Arc::new(ArrayFormatter)).unwrap();
    let error = handler
        .handle(get_record(Level::Warning, "test"))
        .unwrap_err();
    assert_eq!(
        (
            error.class.as_str(),
            error.message.to_string_lossy().starts_with(
                "SqsHandler accepts only formatted records as a string\nThe exception occurred while attempting to log: test"
            ),
            sent.lock().unwrap().len()
        ),
        ("InvalidArgumentException", true, 0)
    );
}
