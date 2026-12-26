//! GelfHandlerTest.php at monolog/monolog e371dd28. The mocked
//! `Gelf\Publisher` is a test publisher that keeps the messages it gets.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/GelfHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_graylog2_gelf_php::{Message, MessageInterface, PublisherInterface};
use php2rs_seldaek_monolog::formatter::GelfMessageFormatter;
use php2rs_seldaek_monolog::handler::{FormattableHandlerInterface, GelfHandler, HandlerInterface};
use php2rs_seldaek_monolog::{Level, LogRecord, shared};

use crate::support::{Record, array, get_record};

/// The publisher mock.
#[derive(Debug, Default, Clone)]
struct MockPublisher {
    published: Arc<Mutex<Vec<String>>>,
}

impl PublisherInterface for MockPublisher {
    fn publish(&self, message: &dyn MessageInterface) -> Result<(), Thrown> {
        self.published.lock().unwrap().push(format!("{message:?}"));
        Ok(())
    }
}

/// `getMessagePublisher()`.
fn get_message_publisher() -> MockPublisher {
    MockPublisher::default()
}

/// `getHandler($messagePublisher)`.
fn get_handler(message_publisher: &MockPublisher) -> GelfHandler {
    GelfHandler::new(Box::new(message_publisher.clone()), Level::Debug, true).unwrap()
}

#[test]
fn testConstruct() {
    let handler = GelfHandler::new(Box::new(get_message_publisher()), Level::Debug, true);
    assert!(handler.is_ok());
}

/// The expected message: level, facility, short message and timestamp.
fn expected_message(level: i64, record: &LogRecord) -> Message {
    let mut expected = Message::new();
    expected
        .set_level(level)
        .unwrap()
        .set_additional("facility", "test".into())
        .unwrap()
        .set_short_message(Some(record.message.as_str().into()))
        .set_timestamp(record.datetime.date());
    expected
}

#[test]
fn testDebug() {
    let record = get_record(Level::Debug, "A test debug message");
    let expected_message = expected_message(7, &record);

    let message_publisher = get_message_publisher();
    let handler = get_handler(&message_publisher);

    handler.handle(record).unwrap();

    assert_eq!(
        vec![format!("{expected_message:?}")],
        message_publisher.published.lock().unwrap().clone()
    );
}

#[test]
fn testWarning() {
    let record = get_record(Level::Warning, "A test warning message");
    let expected_message = expected_message(4, &record);

    let message_publisher = get_message_publisher();
    let handler = get_handler(&message_publisher);

    handler.handle(record).unwrap();

    assert_eq!(
        vec![format!("{expected_message:?}")],
        message_publisher.published.lock().unwrap().clone()
    );
}

#[test]
fn testInjectedGelfMessageFormatter() {
    let record = Record {
        level: Level::Warning,
        message: "A test warning message",
        extra: array([("blarg", "yep".into())]),
        context: array([("from", "logger".into())]),
        ..Record::default()
    }
    .build();

    let mut expected_message = expected_message(4, &record);
    expected_message
        .set_host("mysystem")
        .set_additional("EXTblarg", "yep".into())
        .unwrap()
        .set_additional("CTXfrom", "logger".into())
        .unwrap();

    let message_publisher = get_message_publisher();
    let handler = get_handler(&message_publisher);
    handler
        .set_formatter(shared(GelfMessageFormatter::new(
            Some("mysystem"),
            Some("EXT"),
            "CTX",
            None,
        )))
        .unwrap();
    handler.handle(record).unwrap();

    assert_eq!(
        vec![format!("{expected_message:?}")],
        message_publisher.published.lock().unwrap().clone()
    );
}
