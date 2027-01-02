//! `ErrorLevelActivationStrategy`: activates on records of a level or
//! more severe.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/FingersCrossed/ErrorLevelActivationStrategy.php

use php2rs_compatibility_tools::value::Thrown;

use super::ActivationStrategyInterface;
use crate::{Level, LevelSpec, LogRecord};

/// `new ErrorLevelActivationStrategy($actionLevel)`: activates on records of a
/// level or more severe.
#[derive(Debug, Clone, Copy)]
pub struct ErrorLevelActivationStrategy {
    action_level: Level,
}

impl ErrorLevelActivationStrategy {
    /// `new ErrorLevelActivationStrategy($actionLevel)`;
    /// `Psr\Log\InvalidArgumentException` for an unknown level.
    pub fn new(action_level: impl Into<LevelSpec>) -> Result<Self, Thrown> {
        Ok(Self {
            action_level: action_level.into().to_level()?,
        })
    }
}

impl From<Level> for ErrorLevelActivationStrategy {
    fn from(action_level: Level) -> Self {
        Self { action_level }
    }
}

impl ActivationStrategyInterface for ErrorLevelActivationStrategy {
    fn is_handler_activated(&self, record: &LogRecord) -> bool {
        record.level.value() >= self.action_level.value()
    }
}
