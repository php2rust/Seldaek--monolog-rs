//! `AmqpHandler`: publishes each record to an AMQP exchange, with the
//! level and channel as the routing key.
//!
//! PHP takes the amqp extension's `AMQPExchange` (`publish()`) or
//! php-amqplib's `AMQPChannel` (`basic_publish()`, and
//! `batch_basic_publish()` with `publish_batch()` for a batch). Here
//! they are the [`AmqpExchange`] and [`AmqpChannel`] traits. With the
//! `amqp` feature, a `lapin` channel implements [`AmqpChannel`].
//!
//! Upstream: monolog/monolog src/Monolog/Handler/AmqpHandler.php

use std::fmt;
use std::sync::Mutex;

use php_value::{Key, PhpArray, Thrown, Value, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::formatter::{BatchMode, JsonFormatter};
use crate::shared::lock;
use crate::{LevelSpec, LogRecord, SharedFormatter, shared, utils};

/// The amqp extension's `AMQPExchange`.
pub trait AmqpExchange: Send + Sync {
    /// `publish($message, $routingKey, $flags, $attributes)`.
    fn publish(
        &self,
        message: &[u8],
        routing_key: &str,
        flags: i64,
        attributes: &PhpArray,
    ) -> Result<(), Thrown>;
}

/// php-amqplib's `AMQPMessage`: a body and its properties.
#[derive(Debug, Clone, PartialEq)]
pub struct AmqpMessage {
    /// `$msg->body`.
    pub body: Vec<u8>,
    /// `$msg->get_properties()`.
    pub properties: PhpArray,
}

/// php-amqplib's `AMQPChannel`.
pub trait AmqpChannel: Send + Sync {
    /// `basic_publish($msg, $exchange, $routingKey)`.
    fn basic_publish(
        &self,
        message: AmqpMessage,
        exchange: &str,
        routing_key: &str,
    ) -> Result<(), Thrown>;

    /// `batch_basic_publish($msg, $exchange, $routingKey)`: adds the
    /// message to the batch.
    fn batch_basic_publish(
        &self,
        message: AmqpMessage,
        exchange: &str,
        routing_key: &str,
    ) -> Result<(), Thrown>;

    /// `publish_batch()`: publishes the batch.
    fn publish_batch(&self) -> Result<(), Thrown>;
}

/// `AMQPExchange|AMQPChannel $exchange`.
pub enum AmqpTarget {
    /// The amqp extension's exchange.
    Exchange(Box<dyn AmqpExchange>),
    /// A php-amqplib channel.
    Channel(Box<dyn AmqpChannel>),
}

impl fmt::Debug for AmqpTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Exchange(_) => "Exchange",
            Self::Channel(_) => "Channel",
        })
    }
}

/// `AmqpHandler`.
#[derive(Debug)]
pub struct AmqpHandler {
    base: AbstractHandler,
    exchange: AmqpTarget,
    extra_attributes: Mutex<PhpArray>,
    exchange_name: String,
}

impl AmqpHandler {
    /// `new AmqpHandler($exchange, $exchangeName, $level, $bubble)`. The
    /// exchange name is for a channel; PHP ignores it, with a
    /// deprecation, for an extension exchange.
    pub fn new(
        exchange: AmqpTarget,
        exchange_name: Option<&str>,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        let exchange_name = match exchange {
            AmqpTarget::Channel(_) => exchange_name.unwrap_or_default().to_owned(),
            AmqpTarget::Exchange(_) => String::new(),
        };
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            exchange,
            extra_attributes: Mutex::new(PhpArray::new()),
            exchange_name,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `getExtraAttributes()`.
    pub fn get_extra_attributes(&self) -> PhpArray {
        lock(&self.extra_attributes).clone()
    }

    /// `setExtraAttributes($extraAttributes)`: properties added to each
    /// message, after the delivery mode and content type.
    pub fn set_extra_attributes(&self, extra_attributes: PhpArray) -> &Self {
        *lock(&self.extra_attributes) = extra_attributes;
        self
    }

    /// `getRoutingKey($record)`: `level.channel` in lower case.
    pub fn get_routing_key(record: &LogRecord) -> String {
        format!("{}.{}", record.level.case_name(), record.channel).to_lowercase()
    }

    /// The message properties: delivery mode 2 and a JSON content type,
    /// then the extra attributes.
    fn attributes(&self) -> PhpArray {
        let mut attributes = PhpArray::new();
        attributes.insert("delivery_mode", 2.into());
        attributes.insert("content_type", "application/json".into());
        let extra = lock(&self.extra_attributes);
        if !extra.is_empty() {
            // array_merge(): string keys replace, int keys are appended.
            for (key, value) in extra.iter() {
                match key {
                    Key::Str(_) => attributes.insert(key.clone(), value.clone()),
                    Key::Int(_) => {
                        let _ = attributes.push(value.clone());
                    }
                }
            }
        }
        attributes
    }

    /// `createAmqpMessage($data)`.
    fn create_amqp_message(&self, data: Vec<u8>) -> AmqpMessage {
        AmqpMessage {
            body: data,
            properties: self.attributes(),
        }
    }

    /// The message body: the formatted record, or the JSON of a GELF
    /// message's `toArray()`.
    fn data(formatted: &Value) -> Result<Vec<u8>, Thrown> {
        if let Value::Object(object) = formatted
            && object.instance_of("Gelf\\Message")
            && let Some(array) = object.call_method("toArray", &[])
        {
            return Ok(utils::json_encode(&array?, Some(0), true)?.into_bytes());
        }
        Ok(ops::to_string(formatted)?.as_bytes().to_vec())
    }

    /// `close()`: nothing to close.
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    const fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }
}

impl AbstractProcessingHandler for AmqpHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(JsonFormatter::new(BatchMode::Json, false)))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let data = Self::data(&record.formatted)?;
        let routing_key = Self::get_routing_key(&record);
        match &self.exchange {
            AmqpTarget::Exchange(exchange) => {
                exchange.publish(&data, &routing_key, 0, &self.attributes())
            }
            AmqpTarget::Channel(channel) => channel.basic_publish(
                self.create_amqp_message(data),
                &self.exchange_name,
                &routing_key,
            ),
        }
    }

    /// `handleBatch($records)`: for a channel, one batch publish of the
    /// records this handler takes.
    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        let AmqpTarget::Channel(channel) = &self.exchange else {
            for record in records {
                super::handle_processing(self, record)?;
            }
            return Ok(());
        };
        for record in records {
            if !self.base.is_handling(&record) {
                continue;
            }
            let record = if self.base.has_processors() {
                self.base.process_record(record)?
            } else {
                record
            };
            let data = Self::data(&self.get_formatter()?.format(&record)?)?;
            channel.batch_basic_publish(
                self.create_amqp_message(data),
                &self.exchange_name,
                &Self::get_routing_key(&record),
            )?;
        }
        channel.publish_batch()
    }
}

processing_handler!(AmqpHandler, reset = reset_handler);

/// A `lapin` channel as php-amqplib's `AMQPChannel`. lapin publishes
/// each message at once, so a batch is a publish per message.
#[cfg(feature = "amqp")]
mod lapin_channel {
    use futures_lite::future::block_on;
    use lapin::options::BasicPublishOptions;
    use lapin::{BasicProperties, Channel};
    use php_value::{Key, PhpArray, Thrown, Value, ops};

    use super::{AmqpChannel, AmqpMessage};

    /// A lapin error as php-amqplib's exception.
    fn thrown(error: &lapin::Error) -> Thrown {
        Thrown::new(
            "PhpAmqpLib\\Exception\\AMQPRuntimeException",
            error.to_string(),
            0,
        )
    }

    /// The message properties that AMQP defines as text or numbers;
    /// `headers` and other keys are left out.
    fn properties(attributes: &PhpArray) -> BasicProperties {
        let mut properties = BasicProperties::default();
        for (key, value) in attributes.iter() {
            let Key::Str(name) = key else {
                continue;
            };
            let text = || {
                ops::to_string(value).map_or_else(
                    |_| String::new().into(),
                    |s| String::from_utf8_lossy(s.as_bytes()).as_ref().into(),
                )
            };
            let number = || match value {
                Value::Int(i) => u64::try_from(*i).unwrap_or_default(),
                _ => 0,
            };
            properties = match name.as_bytes() {
                b"content_type" => properties.with_content_type(text()),
                b"content_encoding" => properties.with_content_encoding(text()),
                b"delivery_mode" => {
                    properties.with_delivery_mode(u8::try_from(number()).unwrap_or(u8::MAX))
                }
                b"priority" => properties.with_priority(u8::try_from(number()).unwrap_or(u8::MAX)),
                b"correlation_id" => properties.with_correlation_id(text()),
                b"reply_to" => properties.with_reply_to(text()),
                b"expiration" => properties.with_expiration(text()),
                b"message_id" => properties.with_message_id(text()),
                b"timestamp" => properties.with_timestamp(number()),
                b"type" => properties.with_type(text()),
                b"user_id" => properties.with_user_id(text()),
                b"app_id" => properties.with_app_id(text()),
                b"cluster_id" => properties.with_cluster_id(text()),
                _ => properties,
            };
        }
        properties
    }

    impl AmqpChannel for Channel {
        fn basic_publish(
            &self,
            message: AmqpMessage,
            exchange: &str,
            routing_key: &str,
        ) -> Result<(), Thrown> {
            block_on(async {
                Self::basic_publish(
                    self,
                    exchange.into(),
                    routing_key.into(),
                    BasicPublishOptions::default(),
                    &message.body,
                    properties(&message.properties),
                )
                .await?
                .await
            })
            .map(|_| ())
            .map_err(|error| thrown(&error))
        }

        fn batch_basic_publish(
            &self,
            message: AmqpMessage,
            exchange: &str,
            routing_key: &str,
        ) -> Result<(), Thrown> {
            AmqpChannel::basic_publish(self, message, exchange, routing_key)
        }

        fn publish_batch(&self) -> Result<(), Thrown> {
            Ok(())
        }
    }
}
