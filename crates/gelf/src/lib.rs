//! An unofficial Rust port of
//! [graylog2/gelf-php](https://github.com/bzikarsky/gelf-php) 2.0.2: GELF
//! messages for Graylog over UDP, TCP, HTTP and AMQP, and a PSR-3 logger.
//!
//! ```
//! use php2rs_graylog2_gelf_php::transport::{UdpTransport, shared_transport};
//! use php2rs_graylog2_gelf_php::{Message, MessageInterface, Publisher, PublisherInterface};
//!
//! let mut message = Message::new();
//! message.set_short_message(Some("The disk is almost full.".into()));
//! assert_eq!(message.get_version(), "1.1");
//!
//! // UDP needs no answer from the server.
//! let transport = UdpTransport::new("127.0.0.1", 12201, UdpTransport::CHUNK_SIZE_LAN).unwrap();
//! let publisher = Publisher::new(Some(shared_transport(transport)), None);
//! publisher.publish(&message).unwrap();
//! ```
//!
//! The [list of differences from PHP][differences] is in the repository.
//!
//! [differences]: https://github.com/php2rust/Seldaek--monolog-rs/blob/main/crates/gelf/docs/differences.md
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
