//! `NoopHandler`: takes every record, does nothing with it, and lets it
//! bubble on. Useful to stop a handler stack from being empty.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/NoopHandler.php

use php2rs_compatibility_tools::value::Thrown;

use super::HandlerInterface;
use crate::LogRecord;

/// Handles every record and does nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NoopHandler;

impl HandlerInterface for NoopHandler {
    fn is_handling(&self, _: &LogRecord) -> bool {
        true
    }

    fn handle(&self, _: LogRecord) -> Result<bool, Thrown> {
        Ok(false)
    }
}
