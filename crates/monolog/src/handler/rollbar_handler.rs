//! `RollbarHandler`: sends errors to Rollbar.
//!
//! If the context holds a `payload` key, that is used as an array of
//! payload options to the Rollbar logger's `log()` method. Rollbar's
//! context is the record's context and extra, merged, and then a few keys
//! on top: `level` (the Rollbar level name), `monolog_level` (the Monolog
//! level name, as Rollbar has only 5 levels and Monolog 8), `channel` and
//! `datetime` (a Unix timestamp).
//!
//! PHP takes a rollbar/rollbar `RollbarLogger`; here it is the
//! [`RollbarLogger`] trait, and [`RollbarApiLogger`](super::RollbarApiLogger)
//! sends to Rollbar's API. PHP's shutdown function for `close()` is the
//! handler's `Drop`.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/RollbarHandler.php

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::throwable::ThrowableObject;
use crate::utils::array_merge;
use crate::{Level, LevelSpec, LogRecord};

/// rollbar/rollbar's `RollbarLogger`: the two methods the handler calls.
pub trait RollbarLogger: Send + Sync {
    /// `log($level, $toLog, $context)`: `to_log` is the message text or
    /// an exception object.
    fn log(&self, level: &str, to_log: &Value, context: &PhpArray) -> Result<(), Thrown>;

    /// `flush()`: sends what the logger has queued.
    fn flush(&self) -> Result<(), Thrown>;
}

impl fmt::Debug for dyn RollbarLogger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RollbarLogger")
    }
}

/// `RollbarHandler`: sends errors to Rollbar.
#[derive(Debug)]
pub struct RollbarHandler {
    base: AbstractHandler,
    rollbar_logger: Box<dyn RollbarLogger>,
    /// Whether any log records have been added since the last flush of the
    /// Rollbar notifier.
    has_records: AtomicBool,
    initialized: AtomicBool,
}

impl RollbarHandler {
    /// `new RollbarHandler($rollbarLogger, $level, $bubble)`; PHP's
    /// default level is `Level::Error`.
    pub fn new(
        rollbar_logger: Box<dyn RollbarLogger>,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            rollbar_logger,
            has_records: AtomicBool::new(false),
            initialized: AtomicBool::new(false),
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `toRollbarLevel($level)`: Monolog levels to Rollbar levels.
    pub const fn to_rollbar_level(level: Level) -> &'static str {
        match level {
            Level::Debug => "debug",
            Level::Info | Level::Notice => "info",
            Level::Warning => "warning",
            Level::Error => "error",
            Level::Critical | Level::Alert | Level::Emergency => "critical",
        }
    }

    /// `flush()`.
    pub fn flush(&self) -> Result<(), Thrown> {
        if self.has_records.load(Ordering::Relaxed) {
            self.rollbar_logger.flush()?;
            self.has_records.store(false, Ordering::Relaxed);
        }
        Ok(())
    }

    /// `close()`.
    fn close(&self) -> Result<(), Thrown> {
        self.flush()
    }

    /// `reset()`: a flush error has nowhere to go, as `reset()` returns
    /// nothing.
    fn reset_handler(&self) {
        let _ = self.flush();
        self.base.reset_processors();
    }
}

impl AbstractProcessingHandler for RollbarHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        // __destructor() doesn't get called on Fatal errors
        self.initialized.store(true, Ordering::Relaxed);

        let level = Self::to_rollbar_level(record.level);
        let mut on_top = PhpArray::new();
        on_top.insert("level", level.into());
        on_top.insert("monolog_level", record.level.get_name().into());
        on_top.insert("channel", record.channel.as_str().into());
        on_top.insert("datetime", record.datetime.format("U").into());
        let mut context = array_merge(&array_merge(&record.context, &record.extra), &on_top);

        let exception_key = Key::from("exception");
        let to_log = match context.get(&exception_key) {
            Some(exception) if ThrowableObject::of(exception).is_some() => {
                context.remove(&exception_key).unwrap_or_default()
            }
            _ => Value::String(record.message.as_str().into()),
        };

        self.rollbar_logger.log(level, &to_log, &context)?;

        self.has_records.store(true, Ordering::Relaxed);
        Ok(())
    }
}

processing_handler!(RollbarHandler, reset = reset_handler);

impl Drop for RollbarHandler {
    /// PHP's shutdown function, registered by the first record:
    /// `close()`. Its errors cannot go anywhere.
    fn drop(&mut self) {
        if self.initialized.load(Ordering::Relaxed) {
            let _ = self.close();
        }
    }
}
