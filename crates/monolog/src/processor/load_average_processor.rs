//! `LoadAverageProcessor`: adds the system load average to
//! `extra.load_average`.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/LoadAverageProcessor.php

use php2rs_compatibility_tools::value::{Thrown, Value};

use super::ProcessorInterface;
use crate::LogRecord;

/// The average that [`LoadAverageProcessor`] reports.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LoadAverage {
    /// `LOAD_1_MINUTE` (0).
    #[default]
    OneMinute = 0,
    /// `LOAD_5_MINUTE` (1).
    FiveMinutes = 1,
    /// `LOAD_15_MINUTE` (2).
    FifteenMinutes = 2,
}

impl TryFrom<i64> for LoadAverage {
    type Error = Thrown;

    /// One of the `LOAD_*` constants; `InvalidArgumentException` for
    /// another number.
    fn try_from(value: i64) -> Result<Self, Thrown> {
        match value {
            0 => Ok(Self::OneMinute),
            1 => Ok(Self::FiveMinutes),
            2 => Ok(Self::FifteenMinutes),
            _ => Err(Thrown::new(
                "InvalidArgumentException",
                format!("Invalid average system load: `{value}`"),
                0,
            )),
        }
    }
}

/// `new LoadAverageProcessor($avgSystemLoad)`: adds the system load average to
/// `extra.load_average`.
#[derive(Debug, Default, Clone, Copy)]
pub struct LoadAverageProcessor {
    average: LoadAverage,
}

impl LoadAverageProcessor {
    /// `new LoadAverageProcessor($avgSystemLoad)`.
    pub const fn new(average: LoadAverage) -> Self {
        Self { average }
    }
}

impl ProcessorInterface for LoadAverageProcessor {
    fn process(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        if let Some(usage) = sys_getloadavg() {
            let value = match self.average {
                LoadAverage::OneMinute => usage[0],
                LoadAverage::FiveMinutes => usage[1],
                LoadAverage::FifteenMinutes => usage[2],
            };
            record.extra.insert("load_average", Value::Float(value));
        }
        Ok(record)
    }
}

/// `sys_getloadavg()`. PHP has no such function on Windows, and the
/// record is left as it is there.
#[cfg(not(windows))]
fn sys_getloadavg() -> Option<[f64; 3]> {
    let load = sysinfo::System::load_average().ok()?;
    Some([load.one, load.five, load.fifteen])
}

/// `function_exists('sys_getloadavg')` is false on Windows.
#[cfg(windows)]
const fn sys_getloadavg() -> Option<[f64; 3]> {
    None
}
