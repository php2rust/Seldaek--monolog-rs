//! `NullHandler`: takes every record at or above its level and discards
//! it, so nothing after it gets those records.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/NullHandler.php

use php2rs_compatibility_tools::value::Thrown;

use super::HandlerInterface;
use crate::{Level, LevelSpec, LogRecord};

/// Discards records at or above its level, and stops their bubbling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NullHandler {
    level: Level,
}

impl Default for NullHandler {
    fn default() -> Self {
        Self {
            level: Level::Debug,
        }
    }
}

impl NullHandler {
    /// `new NullHandler($level)`: an unknown level is
    /// `Psr\Log\InvalidArgumentException`.
    pub fn new(level: impl Into<LevelSpec>) -> Result<Self, Thrown> {
        Ok(Self {
            level: level.into().to_level()?,
        })
    }
}

impl HandlerInterface for NullHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        record.level.value() >= self.level.value()
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        Ok(record.level.value() >= self.level.value())
    }
}
