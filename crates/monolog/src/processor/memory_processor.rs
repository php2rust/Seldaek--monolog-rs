//! `MemoryProcessor` and its two processors: they add the memory the
//! process uses to `extra`.
//!
//! PHP reports the memory of its own allocator (`memory_get_usage()`).
//! A Rust program has no such allocator, so these processors report the
//! physical memory of the process (its resident set size, from
//! `/proc/self/statm` on Linux). The peak is
//! the largest value read so far in this process.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/MemoryProcessor.php src/Monolog/Processor/MemoryUsageProcessor.php src/Monolog/Processor/MemoryPeakUsageProcessor.php

use std::sync::atomic::{AtomicI64, Ordering};

use php2rs_compatibility_tools::value::{Thrown, Value, numeric};

use super::ProcessorInterface;
use crate::LogRecord;

/// The largest memory use read so far.
static PEAK: AtomicI64 = AtomicI64::new(0);

/// `MemoryProcessor`'s options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the two boolean arguments of MemoryProcessor's constructor"
)]
pub struct MemoryUsage {
    /// `$realUsage`: kept for the PHP signature. Both values are the
    /// physical memory of the process here.
    pub real_usage: bool,
    /// `$useFormatting`: `"1.5 MB"` instead of a number of bytes.
    pub use_formatting: bool,
}

impl Default for MemoryUsage {
    fn default() -> Self {
        Self {
            real_usage: true,
            use_formatting: true,
        }
    }
}

impl MemoryUsage {
    /// `formatBytes($bytes)`.
    fn format_bytes(self, bytes: i64) -> Value {
        if !self.use_formatting {
            return Value::Int(bytes);
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP divides the integer as a float"
        )]
        let size = bytes as f64;
        let text = if bytes > 1024 * 1024 {
            format!("{} MB", float_to_string(round2(size / 1024.0 / 1024.0)))
        } else if bytes > 1024 {
            format!("{} KB", float_to_string(round2(size / 1024.0)))
        } else {
            format!("{bytes} B")
        };
        Value::from(text)
    }
}

/// `round($value, 2)`.
fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// `(string) $float`.
fn float_to_string(value: f64) -> String {
    numeric::float_to_string(value)
}

/// `memory_get_usage()`: the physical memory of the process, and the
/// largest value read so far.
fn memory_get_usage() -> (i64, i64) {
    let usage = memory_stats::memory_stats().map_or(0, |stats| {
        i64::try_from(stats.physical_mem).unwrap_or(i64::MAX)
    });
    let peak = PEAK.fetch_max(usage, Ordering::Relaxed).max(usage);
    (usage, peak)
}

/// `new MemoryUsageProcessor($realUsage, $useFormatting)`: adds
/// `extra.memory_usage`.
#[derive(Debug, Default, Clone, Copy)]
pub struct MemoryUsageProcessor(pub MemoryUsage);

impl ProcessorInterface for MemoryUsageProcessor {
    fn process(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        let (usage, _) = memory_get_usage();
        record
            .extra
            .insert("memory_usage", self.0.format_bytes(usage));
        Ok(record)
    }
}

/// `new MemoryPeakUsageProcessor($realUsage, $useFormatting)`: adds
/// `extra.memory_peak_usage`.
#[derive(Debug, Default, Clone, Copy)]
pub struct MemoryPeakUsageProcessor(pub MemoryUsage);

impl ProcessorInterface for MemoryPeakUsageProcessor {
    fn process(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        let (_, peak) = memory_get_usage();
        record
            .extra
            .insert("memory_peak_usage", self.0.format_bytes(peak));
        Ok(record)
    }
}
