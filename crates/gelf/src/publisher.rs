//! `Gelf\Publisher` and `Gelf\PublisherInterface`: validates a message
//! and sends it with every transport.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Publisher.php src/Gelf/PublisherInterface.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

use crate::transport::SharedTransport;
use crate::{MessageInterface, MessageValidator, MessageValidatorInterface};

/// `PublisherInterface`: validates a message and sends it.
pub trait PublisherInterface: fmt::Debug + Send + Sync {
    /// `publish($message)`.
    fn publish(&self, message: &dyn MessageInterface) -> Result<(), Thrown>;
}

/// `Publisher`: validates a message and sends it with each of its transports.
#[derive(Debug)]
pub struct Publisher {
    transports: Vec<SharedTransport>,
    message_validator: Box<dyn MessageValidatorInterface>,
}

impl Publisher {
    /// `new Publisher($transport, $messageValidator)`: the default
    /// validator is a [`MessageValidator`].
    pub fn new(
        transport: Option<SharedTransport>,
        message_validator: Option<Box<dyn MessageValidatorInterface>>,
    ) -> Self {
        let mut publisher = Self {
            transports: Vec::new(),
            message_validator: message_validator.unwrap_or_else(|| Box::new(MessageValidator)),
        };
        if let Some(transport) = transport {
            publisher.add_transport(transport);
        }
        publisher
    }

    /// `addTransport($transport)`: a transport that is already there
    /// (the same object) is not added again.
    pub fn add_transport(&mut self, transport: SharedTransport) {
        if !self
            .transports
            .iter()
            .any(|known| SharedTransport::ptr_eq(known, &transport))
        {
            self.transports.push(transport);
        }
    }

    /// `getTransports()`.
    pub fn get_transports(&self) -> &[SharedTransport] {
        &self.transports
    }

    /// `getMessageValidator()`.
    pub fn get_message_validator(&self) -> &dyn MessageValidatorInterface {
        &*self.message_validator
    }
}

impl PublisherInterface for Publisher {
    /// No transport, or a message that is not valid, is a
    /// `RuntimeException`.
    fn publish(&self, message: &dyn MessageInterface) -> Result<(), Thrown> {
        if self.transports.is_empty() {
            return Err(Thrown::new(
                "RuntimeException",
                "Publisher requires at least one transport",
                0,
            ));
        }
        let mut reason = String::new();
        if !self.message_validator.validate(message, &mut reason)? {
            return Err(Thrown::new(
                "RuntimeException",
                format!("Message is invalid: {reason}"),
                0,
            ));
        }
        for transport in &self.transports {
            transport.send(message)?;
        }
        Ok(())
    }
}
