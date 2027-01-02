//! `Gelf\Transport\IgnoreErrorTransportWrapper`: a transport whose
//! errors are kept, not thrown.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Transport/IgnoreErrorTransportWrapper.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::Thrown;

use super::{SharedTransport, TransportInterface, lock};
use crate::MessageInterface;

/// `IgnoreErrorTransportWrapper`: a transport whose errors are kept, not
/// thrown.
#[derive(Debug)]
pub struct IgnoreErrorTransportWrapper {
    transport: SharedTransport,
    last_error: Mutex<Option<Thrown>>,
}

impl IgnoreErrorTransportWrapper {
    /// `new IgnoreErrorTransportWrapper($transport)`.
    pub const fn new(transport: SharedTransport) -> Self {
        Self {
            transport,
            last_error: Mutex::new(None),
        }
    }

    /// `getLastError()`: the error that the wrapper kept, if the transport gave
    /// one.
    pub fn get_last_error(&self) -> Option<Thrown> {
        lock(&self.last_error).clone()
    }
}

impl TransportInterface for IgnoreErrorTransportWrapper {
    /// 0 when the transport fails.
    fn send(&self, message: &dyn MessageInterface) -> Result<usize, Thrown> {
        match self.transport.send(message) {
            Ok(byte_count) => Ok(byte_count),
            Err(error) => {
                *lock(&self.last_error) = Some(error);
                Ok(0)
            }
        }
    }
}
