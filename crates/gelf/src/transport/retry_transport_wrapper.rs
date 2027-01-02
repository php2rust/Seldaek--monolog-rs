//! `Gelf\Transport\RetryTransportWrapper`: sends again after an error
//! that the matcher accepts, at most `max_retries` times.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Transport/RetryTransportWrapper.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

use super::{SharedTransport, TransportInterface};
use crate::MessageInterface;

/// The exception matcher: whether to retry after an error.
pub type ExceptionMatcher = Box<dyn Fn(&Thrown) -> bool + Send + Sync>;

/// `RetryTransportWrapper`: sends again after an error that the matcher
/// accepts, at most `max_retries` times.
pub struct RetryTransportWrapper {
    transport: SharedTransport,
    max_retries: usize,
    exception_matcher: ExceptionMatcher,
}

impl fmt::Debug for RetryTransportWrapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RetryTransportWrapper")
            .field("transport", &self.transport)
            .field("max_retries", &self.max_retries)
            .finish_non_exhaustive()
    }
}

impl RetryTransportWrapper {
    /// `new RetryTransportWrapper($transport, $maxRetries,
    /// $exceptionMatcher)`: no matcher retries after any error; 0
    /// retries means no limit.
    pub fn new(
        transport: SharedTransport,
        max_retries: usize,
        exception_matcher: Option<ExceptionMatcher>,
    ) -> Self {
        Self {
            transport,
            max_retries,
            exception_matcher: exception_matcher.unwrap_or_else(|| Box::new(|_| true)),
        }
    }

    /// `getTransport()`.
    pub fn get_transport(&self) -> &SharedTransport {
        &self.transport
    }
}

impl TransportInterface for RetryTransportWrapper {
    fn send(&self, message: &dyn MessageInterface) -> Result<usize, Thrown> {
        let mut tries = 0;
        loop {
            tries += 1;
            match self.transport.send(message) {
                Ok(byte_count) => return Ok(byte_count),
                Err(error) => {
                    if self.max_retries != 0 && tries > self.max_retries {
                        return Err(error);
                    }
                    if !(self.exception_matcher)(&error) {
                        return Err(error);
                    }
                }
            }
        }
    }
}
