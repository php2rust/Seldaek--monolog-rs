//! `FrankenPhpHandler`: logs records with `FrankenPHP`'s `frankenphp_log()`.
//!
//! This handler requires a `NormalizerFormatter` to function and expects
//! an array in `$record->formatted`. `FrankenPHP`'s `frankenphp_log()` is the
//! [`FrankenPhpLog`] trait, which the server gives; without it the
//! constructor fails as PHP's does when the function does not exist.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/FrankenPhpHandler.php

use std::fmt;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::missing_extension_exception::missing_extension_exception;
use crate::formatter::NormalizerFormatter;
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, shared};

/// `FRANKENPHP_LOG_LEVEL_DEBUG` (slog's `LevelDebug`).
pub const FRANKENPHP_LOG_LEVEL_DEBUG: i64 = -4;
/// `FRANKENPHP_LOG_LEVEL_INFO` (slog's `LevelInfo`).
pub const FRANKENPHP_LOG_LEVEL_INFO: i64 = 0;
/// `FRANKENPHP_LOG_LEVEL_WARN` (slog's `LevelWarn`).
pub const FRANKENPHP_LOG_LEVEL_WARN: i64 = 4;
/// `FRANKENPHP_LOG_LEVEL_ERROR` (slog's `LevelError`).
pub const FRANKENPHP_LOG_LEVEL_ERROR: i64 = 8;

/// `FrankenPHP`'s `frankenphp_log($message, $level, $context)`.
pub trait FrankenPhpLog: Send + Sync {
    /// Logs `message` at a slog `level`, with `context` as structured
    /// attributes.
    fn log(&self, message: &str, level: i64, context: &PhpArray);
}

impl fmt::Debug for dyn FrankenPhpLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FrankenPhpLog")
    }
}

/// `FrankenPhpHandler`: logs records with `FrankenPHP`'s `frankenphp_log()`.
#[derive(Debug)]
pub struct FrankenPhpHandler {
    base: AbstractHandler,
    frankenphp: Box<dyn FrankenPhpLog>,
}

impl FrankenPhpHandler {
    /// `new FrankenPhpHandler($level, $bubble)`, with `FrankenPHP`'s
    /// `frankenphp_log()`, or `None` when it is not available.
    pub fn new(
        frankenphp: Option<Box<dyn FrankenPhpLog>>,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        let Some(frankenphp) = frankenphp else {
            return Err(missing_extension_exception(
                "You must run this handler under FrankenPHP, the frankenphp_log() function is not available",
            ));
        };
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            frankenphp,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `toFrankenPhpLevel($level)`: Monolog levels to `FrankenPHP`'s
    /// slog-based levels.
    ///
    /// slog's docs state its gap of 4 between named levels matches
    /// OpenTelemetry's `SeverityNumber` mapping, converted by subtracting 9.
    /// Applying that same subtraction to OpenTelemetry's own Syslog
    /// severity mapping for the 4 extra RFC 5424 levels slog has no
    /// constant for keeps this scale traceable to that spec instead of an
    /// arbitrary choice.
    pub const fn to_frankenphp_level(level: Level) -> i64 {
        match level {
            Level::Debug => FRANKENPHP_LOG_LEVEL_DEBUG,
            Level::Info => FRANKENPHP_LOG_LEVEL_INFO,
            Level::Notice => 1,
            Level::Warning => FRANKENPHP_LOG_LEVEL_WARN,
            Level::Error => FRANKENPHP_LOG_LEVEL_ERROR,
            Level::Critical => 9,
            Level::Alert => 10,
            Level::Emergency => 12,
        }
    }

    /// `writeFrankenPhpLog($message, $level, $context)`.
    fn write_frankenphp_log(&self, message: &str, level: i64, mut context: PhpArray) {
        // frankenphp_log() merges $context into the same JSON object it
        // already fills with "msg", "level" and "ts", so drop Monolog's
        // duplicates of those three. level_name still carries the Monolog
        // level name, which slog's own severity cannot express.
        for key in ["message", "level", "datetime"] {
            context.remove(&Key::from(key));
        }
        self.frankenphp.log(message, level, &context);
    }

    /// `close()`: nothing to close.
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    const fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }
}

impl AbstractProcessingHandler for FrankenPhpHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(NormalizerFormatter::default()))
    }

    /// A formatted record that is not an array is the `TypeError` of
    /// `writeFrankenPhpLog()`'s typed parameter.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let Value::Array(context) = record.formatted else {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "Monolog\\Handler\\FrankenPhpHandler::writeFrankenPhpLog(): Argument #3 ($context) must be of type array, {} given",
                    record.formatted.debug_type()
                ),
                0,
            ));
        };
        self.write_frankenphp_log(
            &record.message,
            Self::to_frankenphp_level(record.level),
            context,
        );
        Ok(())
    }
}

processing_handler!(FrankenPhpHandler, reset = reset_handler);
