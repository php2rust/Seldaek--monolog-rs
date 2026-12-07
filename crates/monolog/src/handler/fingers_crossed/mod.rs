//! When a `FingersCrossedHandler` starts to pass its buffered records on.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/FingersCrossed/ActivationStrategyInterface.php

mod channel_level_activation_strategy;
mod error_level_activation_strategy;

pub use self::channel_level_activation_strategy::ChannelLevelActivationStrategy;
pub use self::error_level_activation_strategy::ErrorLevelActivationStrategy;
use crate::LogRecord;

/// `ActivationStrategyInterface`.
pub trait ActivationStrategyInterface: Send + Sync {
    /// `isHandlerActivated($record)`: whether `record` starts the
    /// handler.
    fn is_handler_activated(&self, record: &LogRecord) -> bool;
}
