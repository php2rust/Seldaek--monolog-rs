//! `HandlerWrapper`: forwards every call to a nested handler, as a base
//! for handlers that change only some of its behaviour.
//!
//! PHP's wrapper throws `LogicException` when a processor or formatter
//! call reaches a nested handler that takes none. Here the wrapper is
//! processable or formattable only when its nested handler is, so such a
//! call cannot be written.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/HandlerWrapper.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

use super::{FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface};
use crate::{LogRecord, SharedHandler};

/// `new HandlerWrapper($handler)`: forwards every call to a nested handler, as
/// a base for handlers that change only some of its behaviour.
pub struct HandlerWrapper {
    handler: SharedHandler,
}

impl fmt::Debug for HandlerWrapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HandlerWrapper")
            .field("handler", &self.handler.class())
            .finish()
    }
}

impl HandlerWrapper {
    /// `new HandlerWrapper($handler)`.
    pub fn new(handler: SharedHandler) -> Self {
        Self { handler }
    }

    /// The nested handler.
    pub const fn handler(&self) -> &SharedHandler {
        &self.handler
    }
}

impl HandlerInterface for HandlerWrapper {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.handler.is_handling(record)
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        self.handler.handle(record)
    }

    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        self.handler.handle_batch(records)
    }

    fn close(&self) -> Result<(), Thrown> {
        self.handler.close()
    }

    fn reset(&self) {
        self.handler.reset();
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        self.handler.as_processable()
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        self.handler.as_formattable()
    }
}
