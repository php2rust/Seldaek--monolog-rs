//! `Gelf\Transport`: how messages reach a Graylog server.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Transport/TransportInterface.php src/Gelf/Transport/AbstractTransport.php

use std::any::Any;
use std::fmt;
#[expect(
    clippy::disallowed_types,
    reason = "a publisher, a wrapper and the caller share a transport object"
)]
use std::sync::Arc;
use std::sync::{Mutex, MutexGuard};

use php2rs_compatibility_tools::value::Thrown;

use crate::MessageInterface;
use crate::encoder::SharedEncoder;

mod amqp_transport;
mod http_transport;
mod ignore_error_transport_wrapper;
mod keep_alive_retry_transport_wrapper;
mod retry_transport_wrapper;
mod ssl_options;
mod stream_socket_client;
mod tcp_transport;
mod udp_transport;

pub use self::amqp_transport::AmqpTransport;
pub use self::http_transport::HttpTransport;
pub use self::ignore_error_transport_wrapper::IgnoreErrorTransportWrapper;
pub use self::keep_alive_retry_transport_wrapper::KeepAliveRetryTransportWrapper;
pub use self::retry_transport_wrapper::{ExceptionMatcher, RetryTransportWrapper};
pub use self::ssl_options::SslOptions;
pub use self::stream_socket_client::{SocketClient, StreamSocketClient};
pub use self::tcp_transport::TcpTransport;
pub use self::udp_transport::UdpTransport;

/// `TransportInterface`: sends one message to a Graylog server.
pub trait TransportInterface: fmt::Debug + Send + Sync + Any {
    /// `send($message)`: the number of bytes (or UDP chunks) sent.
    fn send(&self, message: &dyn MessageInterface) -> Result<usize, Thrown>;
}

/// A transport, shared as PHP shares the object.
#[expect(
    clippy::disallowed_types,
    reason = "a publisher, a wrapper and the caller share a transport object"
)]
pub type SharedTransport = Arc<dyn TransportInterface>;

/// A transport as a [`SharedTransport`].
#[expect(
    clippy::disallowed_types,
    reason = "a publisher, a wrapper and the caller share a transport object"
)]
pub fn shared_transport(transport: impl TransportInterface) -> SharedTransport {
    Arc::new(transport)
}

/// Locks a mutex. A panic while the lock was held is a bug, so a
/// poisoned lock panics too.
#[expect(
    clippy::expect_used,
    reason = "guide #handling-poison: a poisoned lock propagates the other thread's panic"
)]
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .expect("a thread panicked while it held a GELF transport lock")
}

/// `AbstractTransport`: the message encoder of a transport.
#[derive(Debug)]
pub(crate) struct AbstractTransport {
    message_encoder: Mutex<SharedEncoder>,
}

impl AbstractTransport {
    /// `new AbstractTransport($messageEncoder)`.
    pub(crate) const fn new(message_encoder: SharedEncoder) -> Self {
        Self {
            message_encoder: Mutex::new(message_encoder),
        }
    }

    /// `setMessageEncoder($encoder)`.
    pub(crate) fn set_message_encoder(&self, encoder: SharedEncoder) {
        *lock(&self.message_encoder) = encoder;
    }

    /// `getMessageEncoder()`.
    pub(crate) fn get_message_encoder(&self) -> SharedEncoder {
        SharedEncoder::clone(&lock(&self.message_encoder))
    }
}
