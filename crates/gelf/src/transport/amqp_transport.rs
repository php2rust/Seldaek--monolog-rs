//! `Gelf\Transport\AmqpTransport`: messages published to an AMQP
//! exchange, with the name of a queue as the routing key.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Transport/AmqpTransport.php

use std::fmt;

use php2rs_compatibility_tools::value::{PhpArray, Thrown};

use super::{AbstractTransport, TransportInterface};
use crate::MessageInterface;
use crate::amqp::{AMQP_DURABLE, AMQP_NOPARAM, AmqpExchange, AmqpQueue};
use crate::encoder::{JsonEncoder, SharedEncoder, shared_encoder};

/// `AmqpTransport`: messages published to an AMQP exchange, with the name of a
/// queue as the routing key.
pub struct AmqpTransport {
    transport: AbstractTransport,
    exchange: Box<dyn AmqpExchange>,
    queue: Box<dyn AmqpQueue>,
}

impl fmt::Debug for AmqpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AmqpTransport")
            .field("transport", &self.transport)
            .finish_non_exhaustive()
    }
}

impl AmqpTransport {
    /// `new AmqpTransport($exchange, $queue)`.
    pub fn new(exchange: Box<dyn AmqpExchange>, queue: Box<dyn AmqpQueue>) -> Self {
        Self {
            transport: AbstractTransport::new(shared_encoder(JsonEncoder)),
            exchange,
            queue,
        }
    }

    /// `setMessageEncoder($encoder)`.
    pub fn set_message_encoder(&self, encoder: SharedEncoder) -> &Self {
        self.transport.set_message_encoder(encoder);
        self
    }

    /// `getMessageEncoder()`.
    pub fn get_message_encoder(&self) -> SharedEncoder {
        self.transport.get_message_encoder()
    }
}

impl TransportInterface for AmqpTransport {
    /// `send($message)`: always 1. A durable queue gets persistent
    /// messages.
    fn send(&self, message: &dyn MessageInterface) -> Result<usize, Thrown> {
        let raw_message = self.get_message_encoder().encode(message)?;

        let mut attributes = PhpArray::new();
        // Upstream's spelling. The extension reads `content_type`, so this
        // one does not change the message.
        attributes.insert("Content-type", "application/json".into());

        // if queue is durable then mark message as 'persistent'
        if self.queue.get_flags() & AMQP_DURABLE > 0 {
            attributes.insert("delivery_mode", 2.into());
        }

        self.exchange.publish(
            &raw_message,
            &self.queue.get_name(),
            AMQP_NOPARAM,
            &attributes,
        )?;
        Ok(1)
    }
}
