//! `AmqpTransport`, which has no upstream test: what it publishes, on an
//! exchange that keeps its calls, and with the `amqp` feature on a
//! `RabbitMQ` server at `localhost:5672` (user `guest`). Without a server, that test passes,
//! as PHPUnit skips the tests of a server that does not run.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_graylog2_gelf_php::Message;
use php2rs_graylog2_gelf_php::amqp::{AMQP_DURABLE, AMQP_NOPARAM, AmqpExchange, AmqpQueue};
use php2rs_graylog2_gelf_php::encoder::{CompressedJsonEncoder, shared_encoder};
use php2rs_graylog2_gelf_php::transport::{AmqpTransport, TransportInterface};
use rstest::rstest;

/// One `publish()` call: message, routing key, flags, attributes.
type Published = (Vec<u8>, String, i64, PhpArray);

#[derive(Default, Clone)]
struct MockExchange {
    published: Arc<Mutex<Vec<Published>>>,
    fails: bool,
}

impl AmqpExchange for MockExchange {
    fn publish(
        &self,
        message: &[u8],
        routing_key: &str,
        flags: i64,
        attributes: &PhpArray,
    ) -> Result<(), Thrown> {
        if self.fails {
            return Err(Thrown::new("AMQPExchangeException", "closed", 0));
        }
        self.published.lock().unwrap().push((
            message.to_vec(),
            routing_key.to_owned(),
            flags,
            attributes.clone(),
        ));
        Ok(())
    }
}

struct MockQueue(i64);

impl AmqpQueue for MockQueue {
    fn get_name(&self) -> String {
        "logs".to_owned()
    }

    fn get_flags(&self) -> i64 {
        self.0
    }
}

fn message() -> Message {
    let mut message = Message::new();
    message.set_short_message(Some("short".into()));
    message
}

#[rstest]
#[case::transient(AMQP_NOPARAM, None)]
#[case::durable(AMQP_DURABLE, Some(2))]
#[case::durable_and_exclusive(AMQP_DURABLE | 8, Some(2))]
fn a_message_goes_to_the_queue(#[case] flags: i64, #[case] delivery_mode: Option<i64>) {
    let exchange = MockExchange::default();
    let transport = AmqpTransport::new(Box::new(exchange.clone()), Box::new(MockQueue(flags)));
    assert_eq!(transport.send(&message()).unwrap(), 1);

    let mut attributes = PhpArray::new();
    attributes.insert("Content-type", "application/json".into());
    if let Some(mode) = delivery_mode {
        attributes.insert("delivery_mode", Value::Int(mode));
    }
    let published = exchange.published.lock().unwrap().clone();
    let [(body, routing_key, 0, sent)] = published.as_slice() else {
        panic!("one message without flags: {published:?}");
    };
    assert_eq!((routing_key.as_str(), sent), ("logs", &attributes));
    assert!(String::from_utf8_lossy(body).contains("\"short_message\":\"short\""));
}

#[rstest]
fn the_encoder_can_change() {
    let exchange = MockExchange::default();
    let transport = AmqpTransport::new(Box::new(exchange.clone()), Box::new(MockQueue(0)));
    transport.set_message_encoder(shared_encoder(CompressedJsonEncoder::default()));
    transport.send(&message()).unwrap();
    // The header of a zlib stream.
    assert_eq!(exchange.published.lock().unwrap()[0].0[0], 0x78);
}

#[rstest]
fn an_error_of_the_exchange_is_thrown() {
    let exchange = MockExchange {
        fails: true,
        ..MockExchange::default()
    };
    let transport = AmqpTransport::new(Box::new(exchange), Box::new(MockQueue(0)));
    assert_eq!(
        transport.send(&message()).unwrap_err().class,
        "AMQPExchangeException"
    );
}

#[cfg(feature = "amqp")]
#[rstest]
fn a_message_reaches_rabbitmq() {
    use futures_lite::future::block_on;
    use lapin::options::{BasicGetOptions, QueueDeclareOptions, QueueDeleteOptions};
    use lapin::types::FieldTable;
    use lapin::{Connection, ConnectionProperties};
    use php2rs_graylog2_gelf_php::amqp::{LapinExchange, LapinQueue};
    use tokio::runtime::Runtime;

    const QUEUE: &str = "php2rust-gelf-test";
    // lapin does its work on the threads of a tokio runtime.
    let runtime = Runtime::new().unwrap();
    let _context = runtime.enter();
    let Ok(connection) = block_on(Connection::connect(
        "amqp://guest:guest@localhost:5672/%2f",
        ConnectionProperties::default(),
    )) else {
        return;
    };
    let channel = block_on(connection.create_channel()).unwrap();
    let options = QueueDeclareOptions {
        durable: true,
        ..QueueDeclareOptions::default()
    };
    block_on(channel.queue_declare(QUEUE.into(), options, FieldTable::default())).unwrap();

    let transport = AmqpTransport::new(
        Box::new(LapinExchange::new(channel.clone(), "")),
        Box::new(LapinQueue::new(QUEUE, true)),
    );
    assert_eq!(transport.send(&message()).unwrap(), 1);

    let options = BasicGetOptions { no_ack: true };
    let delivery = block_on(channel.basic_get(QUEUE.into(), options))
        .unwrap()
        .unwrap();
    block_on(channel.queue_delete(QUEUE.into(), QueueDeleteOptions::default())).unwrap();
    assert!(String::from_utf8_lossy(&delivery.data).contains("\"short_message\":\"short\""));
    assert_eq!(delivery.properties.delivery_mode(), &Some(2));
    assert_eq!(
        delivery
            .properties
            .content_type()
            .as_ref()
            .unwrap()
            .as_str(),
        "text/plain"
    );
}
