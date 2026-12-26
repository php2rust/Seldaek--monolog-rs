//! A Rust port of graylog2/gelf-php: GELF messages for Graylog, their
//! validation, encoders, the UDP, TCP, HTTP and AMQP transports, and a PSR-3
//! logger.
//!
//! Upstream: none

pub mod amqp;
pub mod encoder;
mod logger;
mod message;
mod message_validator;
mod publisher;
pub mod transport;

pub use self::logger::{Logger, SharedPublisher};
pub use self::message::{Message, MessageInterface, Timestamp};
pub use self::message_validator::{MessageValidator, MessageValidatorInterface};
pub use self::publisher::{Publisher, PublisherInterface};

/// Runs the example of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
