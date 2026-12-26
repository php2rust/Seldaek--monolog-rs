//! Processors: callables that add data to a record (`$record->extra`)
//! before a handler writes it.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/ProcessorInterface.php

mod closure_context_processor;
mod git_processor;
mod hostname_processor;
mod introspection_processor;
mod load_average_processor;
mod memory_processor;
mod mercurial_processor;
mod process_id_processor;
mod psr_log_message_processor;
mod tag_processor;
mod uid_processor;
mod web_processor;

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

pub use self::closure_context_processor::ClosureContextProcessor;
pub use self::git_processor::GitProcessor;
pub use self::hostname_processor::HostnameProcessor;
pub use self::introspection_processor::IntrospectionProcessor;
pub use self::load_average_processor::{LoadAverage, LoadAverageProcessor};
pub use self::memory_processor::{MemoryPeakUsageProcessor, MemoryUsage, MemoryUsageProcessor};
pub use self::mercurial_processor::MercurialProcessor;
pub use self::process_id_processor::ProcessIdProcessor;
pub use self::psr_log_message_processor::PsrLogMessageProcessor;
pub use self::tag_processor::TagProcessor;
pub use self::uid_processor::UidProcessor;
pub use self::web_processor::{ServerData, WebProcessor};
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
