//! `Gelf\Transport\KeepAliveRetryTransportWrapper`: one retry of an
//! HTTP transport whose kept-alive connection gave no answer.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Transport/KeepAliveRetryTransportWrapper.php

use php2rs_compatibility_tools::value::Thrown;

use super::{RetryTransportWrapper, SharedTransport, TransportInterface};
use crate::MessageInterface;

/// `NO_RESPONSE`: the error of an HTTP transport without an answer.
const NO_RESPONSE: &str =
    "Graylog-Server didn't answer properly, expected 'HTTP/1.x 202 Accepted', response is ''";

/// `KeepAliveRetryTransportWrapper`: one retry of an HTTP transport whose
/// kept-alive connection gave no answer.
#[derive(Debug)]
pub struct KeepAliveRetryTransportWrapper {
    wrapper: RetryTransportWrapper,
}

impl KeepAliveRetryTransportWrapper {
    /// `new KeepAliveRetryTransportWrapper($transport)`: PHP takes an
    /// `HttpTransport`; any transport that fails the same way fits.
    pub fn new(transport: SharedTransport) -> Self {
        Self {
            wrapper: RetryTransportWrapper::new(
                transport,
                1,
                Some(Box::new(|error: &Thrown| {
                    error.class == "RuntimeException"
                        && error.message.as_bytes() == NO_RESPONSE.as_bytes()
                })),
            ),
        }
    }

    /// `getTransport()`.
    pub fn get_transport(&self) -> &SharedTransport {
        self.wrapper.get_transport()
    }
}

impl TransportInterface for KeepAliveRetryTransportWrapper {
    fn send(&self, message: &dyn MessageInterface) -> Result<usize, Thrown> {
        self.wrapper.send(message)
    }
}
