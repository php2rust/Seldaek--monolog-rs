//! Formatters: what a handler makes of a record before it writes it.
//!
//! Formatters are configured with `&mut self` methods before they are
//! shared ([`crate::SharedFormatter`]); a shared formatter does not
//! change. PHP's fluent setters (`return $this`) are builder methods here.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/FormatterInterface.php

mod json_formatter;
mod line_formatter;
mod normalizer_formatter;

use php_value::{Thrown, Value};

pub use self::json_formatter::{BatchMode, JsonFormatter};
pub use self::line_formatter::{LineFormatter, StacktracesParser};
pub use self::normalizer_formatter::NormalizerFormatter;
use crate::LogRecord;

/// Formats records (`FormatterInterface`).
pub trait FormatterInterface: Send + Sync {
    /// `format($record)`: the formatted record, a string for most
    /// formatters.
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown>;

    /// `formatBatch($records)`: the formatted records.
    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown>;
}
