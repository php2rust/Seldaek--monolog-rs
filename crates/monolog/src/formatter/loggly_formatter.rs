//! `LogglyFormatter`: JSON for Loggly, with a `timestamp` field.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/LogglyFormatter.php

use php2rs_compatibility_tools::value::{PhpArray, Thrown};

use super::json_formatter::JsonRecord;
use super::json_subclass::json_subclass;
use super::{BatchMode, JsonFormatter};
use crate::LogRecord;

/// `LogglyFormatter`: a `JsonFormatter` that puts the date in
/// `timestamp`, the field Loggly indexes, in place of `datetime`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogglyFormatter {
    json: JsonFormatter,
}

impl Default for LogglyFormatter {
    /// `new LogglyFormatter()`: one record per line (the Loggly bulk
    /// API), without a newline at the end.
    fn default() -> Self {
        Self::new(BatchMode::Newlines, false)
    }
}

impl LogglyFormatter {
    /// `new LogglyFormatter($batchMode, $appendNewline)`.
    pub fn new(batch_mode: BatchMode, append_newline: bool) -> Self {
        Self {
            json: JsonFormatter::new(batch_mode, append_newline),
        }
    }

    /// The `JsonFormatter` settings.
    pub const fn json_formatter(&self) -> &JsonFormatter {
        &self.json
    }

    /// The `JsonFormatter` settings, to change them.
    pub const fn json_formatter_mut(&mut self) -> &mut JsonFormatter {
        &mut self.json
    }
}

impl JsonRecord for LogglyFormatter {
    fn json(&self) -> &JsonFormatter {
        &self.json
    }

    /// Adds `timestamp` and removes `datetime`.
    fn normalize_json(&self, record: &LogRecord) -> Result<PhpArray, Thrown> {
        let mut record_data = self.json.normalize_json_record(record)?;
        record_data.insert(
            "timestamp",
            record.datetime.format("Y-m-d\\TH:i:s.uO").into(),
        );
        record_data.remove(&"datetime".into());
        Ok(record_data)
    }
}

json_subclass!(LogglyFormatter);
