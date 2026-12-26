//! The classes of PHP's amqp extension that a caller gives to
//! [`AmqpTransport`](crate::transport::AmqpTransport), as traits. With the
//! `amqp` feature, [`LapinExchange`] and [`LapinQueue`] implement them for
//! a channel of the `lapin` crate.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Thrown};

/// `AMQP_NOPARAM`.
pub const AMQP_NOPARAM: i64 = 0;
/// `AMQP_DURABLE`.
pub const AMQP_DURABLE: i64 = 2;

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

/// The amqp extension's `AMQPQueue`.
pub trait AmqpQueue: Send + Sync {
    /// `getName()`.
    fn get_name(&self) -> String;

    /// `getFlags()`: a sum of `AMQP_*` constants.
    fn get_flags(&self) -> i64;
}

#[cfg(feature = "amqp")]
pub use self::lapin_client::{LapinExchange, LapinQueue, basic_properties};

#[cfg(feature = "amqp")]
mod lapin_client {
    use futures_lite::future::block_on;
    use lapin::options::BasicPublishOptions;
    use lapin::{BasicProperties, Channel};
    use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, ops};

    use super::{AMQP_DURABLE, AMQP_NOPARAM, AmqpExchange, AmqpQueue};

    /// `AMQP_MANDATORY`.
    const AMQP_MANDATORY: i64 = 1024;
    /// `AMQP_IMMEDIATE`.
    const AMQP_IMMEDIATE: i64 = 2048;

    /// The message properties that AMQP defines as text or numbers;
    /// `headers` and other keys are left out.
    pub fn basic_properties(attributes: &PhpArray) -> BasicProperties {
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

    /// An exchange of a `lapin` channel. `publish()` blocks its thread until
    /// the server has the message, so the connection must run on other
    /// threads, such as those of a multi-thread tokio runtime.
    #[derive(Debug, Clone)]
    pub struct LapinExchange {
        channel: Channel,
        name: String,
    }

    impl LapinExchange {
        /// `new AMQPExchange($channel)` with `setName($name)`; the default
        /// exchange has an empty name.
        pub fn new(channel: Channel, name: &str) -> Self {
            Self {
                channel,
                name: name.to_owned(),
            }
        }
    }

    impl AmqpExchange for LapinExchange {
        /// As the extension does, a message with no `content_type` is
        /// `text/plain`.
        fn publish(
            &self,
            message: &[u8],
            routing_key: &str,
            flags: i64,
            attributes: &PhpArray,
        ) -> Result<(), Thrown> {
            let mut properties = basic_properties(attributes);
            if properties.content_type().is_none() {
                properties = properties.with_content_type("text/plain".into());
            }
            let options = BasicPublishOptions {
                mandatory: flags & AMQP_MANDATORY != 0,
                immediate: flags & AMQP_IMMEDIATE != 0,
            };
            block_on(async {
                self.channel
                    .basic_publish(
                        self.name.as_str().into(),
                        routing_key.into(),
                        options,
                        message,
                        properties,
                    )
                    .await?
                    .await
            })
            .map(|_| ())
            .map_err(|error| Thrown::new("AMQPExchangeException", error.to_string(), 0))
        }
    }

    /// A queue by its name; the application declares it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LapinQueue {
        name: String,
        durable: bool,
    }

    impl LapinQueue {
        /// The queue `name`, declared as `durable` or not.
        pub fn new(name: &str, durable: bool) -> Self {
            Self {
                name: name.to_owned(),
                durable,
            }
        }
    }

    impl AmqpQueue for LapinQueue {
        fn get_name(&self) -> String {
            self.name.clone()
        }

        fn get_flags(&self) -> i64 {
            if self.durable {
                AMQP_DURABLE
            } else {
                AMQP_NOPARAM
            }
        }
    }
}
