//! AmqpHandlerTest.php at monolog/monolog e371dd28. The mocks of the
//! amqp extension's `AMQPExchange` and php-amqplib's `AMQPChannel` are
//! test implementations of `AmqpExchange` and `AmqpChannel` that keep
//! their calls.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/AmqpHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, json};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::formatter::GelfMessageFormatter;
use php2rs_seldaek_monolog::handler::{
    AmqpChannel, AmqpExchange, AmqpHandler, AmqpMessage, AmqpTarget, FormattableHandlerInterface,
    HandlerInterface,
};
use rstest::rstest;

use crate::support::{Record, get, json_decode};

/// One `publish()` call: message, routing key, flags, attributes.
type Published = (Vec<u8>, String, i64, PhpArray);

/// The `AMQPExchange` mock.
#[derive(Debug, Default, Clone)]
struct MockExchange {
    messages: Arc<Mutex<Vec<Published>>>,
}

impl AmqpExchange for MockExchange {
    fn publish(
        &self,
        message: &[u8],
        routing_key: &str,
        flags: i64,
        attributes: &PhpArray,
    ) -> Result<(), Thrown> {
        self.messages.lock().unwrap().push((
            message.to_vec(),
            routing_key.to_owned(),
            flags,
            attributes.clone(),
        ));
        Ok(())
    }
}

/// The `AMQPChannel` mock: `basic_publish()` calls.
#[derive(Debug, Default, Clone)]
struct MockChannel {
    messages: Arc<Mutex<Vec<(AmqpMessage, String, String)>>>,
}

impl AmqpChannel for MockChannel {
    fn basic_publish(
        &self,
        message: AmqpMessage,
        exchange: &str,
        routing_key: &str,
    ) -> Result<(), Thrown> {
        self.messages
            .lock()
            .unwrap()
            .push((message, exchange.to_owned(), routing_key.to_owned()));
        Ok(())
    }

    fn batch_basic_publish(
        &self,
        message: AmqpMessage,
        exchange: &str,
        routing_key: &str,
    ) -> Result<(), Thrown> {
        self.basic_publish(message, exchange, routing_key)
    }

    fn publish_batch(&self) -> Result<(), Thrown> {
        Ok(())
    }
}

fn array<const N: usize>(entries: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// `getRecord(Level::Warning, 'test', ['data' => new \stdClass, 'foo'
/// => 34])`.
fn record() -> php2rs_seldaek_monolog::LogRecord {
    Record {
        context: array([
            ("data", StdClass::object(PhpArray::new())),
            ("foo", 34.into()),
        ]),
        ..Record::default()
    }
    .build()
}

/// The expected message, decoded, without its date.
fn expected_message() -> PhpArray {
    array([
        ("message", "test".into()),
        (
            "context",
            Value::Array(array([
                ("data", Value::Array(PhpArray::new())),
                ("foo", 34.into()),
            ])),
        ),
        ("level", 300.into()),
        ("level_name", "WARNING".into()),
        ("channel", "test".into()),
        ("extra", Value::Array(PhpArray::new())),
    ])
}

/// `json_decode($message, true)` without `datetime`.
fn decode(message: &[u8]) -> PhpArray {
    let Ok(Value::Array(mut decoded)) = json::decode_assoc(message, 512, false) else {
        panic!("not a JSON object");
    };
    decoded.remove(&"datetime".into());
    decoded
}

fn attributes() -> PhpArray {
    array([
        ("delivery_mode", 2.into()),
        ("content_type", "application/json".into()),
    ])
}

#[rstest]
fn testHandleAmqpExt() {
    let exchange = MockExchange::default();
    let handler = AmqpHandler::new(
        AmqpTarget::Exchange(Box::new(exchange.clone())),
        None,
        Level::Debug,
        true,
    )
    .unwrap();

    handler.handle(record()).unwrap();

    let messages = exchange.messages.lock().unwrap();
    let (message, routing_key, flags, attributes_sent) = &messages[0];
    assert_eq!(
        (1, expected_message(), "warning.test", 0, attributes()),
        (
            messages.len(),
            decode(message),
            routing_key.as_str(),
            *flags,
            attributes_sent.clone()
        )
    );
}

#[rstest]
fn testHandlePhpAmqpLib() {
    let channel = MockChannel::default();
    let handler = AmqpHandler::new(
        AmqpTarget::Channel(Box::new(channel.clone())),
        Some("log"),
        Level::Debug,
        true,
    )
    .unwrap();

    handler.handle(record()).unwrap();

    let messages = channel.messages.lock().unwrap();
    let (message, exchange, routing_key) = &messages[0];
    assert_eq!(
        (1, expected_message(), "log", "warning.test", attributes()),
        (
            messages.len(),
            decode(&message.body),
            exchange.as_str(),
            routing_key.as_str(),
            message.properties.clone()
        )
    );
}

#[rstest]
fn testGelfMessageWithInvalidUtf8() {
    let channel = MockChannel::default();
    let handler = AmqpHandler::new(
        AmqpTarget::Channel(Box::new(channel.clone())),
        Some("log"),
        Level::Debug,
        true,
    )
    .unwrap();
    handler
        .set_formatter(Arc::new(GelfMessageFormatter::new(
            Some("localhost"),
            None,
            "ctxt_",
            None,
        )))
        .unwrap();

    // a record message is a Rust `String`: only the context has the byte
    let record = Record {
        message: "café",
        context: array([("file", PhpString::from(b"caf\xe9.txt".to_vec()).into())]),
        ..Record::default()
    }
    .build();
    handler.handle(record.clone()).unwrap();
    handler.handle_batch(vec![record]).unwrap();

    let bodies: Vec<(Value, Value)> = channel
        .messages
        .lock()
        .unwrap()
        .iter()
        .map(|(message, ..)| {
            let body = json_decode(str::from_utf8(&message.body).unwrap());
            (get(&body, "short_message"), get(&body, "_ctxt_file"))
        })
        .collect();
    let expected = (Value::from("café"), Value::from("caf\u{fffd}.txt"));
    assert_eq!(vec![expected.clone(), expected], bodies);
}
