//! Processors: callables that add data to a record (`$record->extra`)
//! before a handler writes it.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/ProcessorInterface.php

use std::fmt;

use php_value::Thrown;

use crate::LogRecord;

/// A processor (`ProcessorInterface`, or any PHP callable that takes and
/// returns a record). What it throws goes to the logger's exception
/// handler.
pub trait ProcessorInterface: Send + Sync {
    /// `__invoke($record)`: the processed record.
    fn process(&self, record: LogRecord) -> Result<LogRecord, Thrown>;

    /// `reset()`, for a processor that implements `ResettableInterface`;
    /// by default nothing happens.
    fn reset(&self) {}
}

/// A processor from a closure: PHP's `fn (LogRecord $record) => ...`.
pub struct ClosureProcessor<F>(F);

/// A processor that calls `f`.
pub const fn from_fn<F>(f: F) -> ClosureProcessor<F>
where
    F: Fn(LogRecord) -> Result<LogRecord, Thrown> + Send + Sync,
{
    ClosureProcessor(f)
}

impl<F> ProcessorInterface for ClosureProcessor<F>
where
    F: Fn(LogRecord) -> Result<LogRecord, Thrown> + Send + Sync,
{
    fn process(&self, record: LogRecord) -> Result<LogRecord, Thrown> {
        (self.0)(record)
    }
}

impl<F> fmt::Debug for ClosureProcessor<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Closure")
    }
}
