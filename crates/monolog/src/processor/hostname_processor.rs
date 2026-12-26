//! `HostnameProcessor`: adds the machine's host name to
//! `extra.hostname`.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/HostnameProcessor.php

use php2rs_compatibility_tools::value::{Thrown, Value};

use super::ProcessorInterface;
use crate::LogRecord;

/// `new HostnameProcessor()`: reads the host name (`gethostname()`) when
/// it is made.
#[derive(Debug, Clone)]
pub struct HostnameProcessor {
    host: String,
}

impl HostnameProcessor {
    /// `new HostnameProcessor()`.
    pub fn new() -> Self {
        Self {
            host: gethostname::gethostname().to_string_lossy().into_owned(),
        }
    }
}

impl Default for HostnameProcessor {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessorInterface for HostnameProcessor {
    fn process(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        record
            .extra
            .insert("hostname", Value::from(self.host.as_str()));
        Ok(record)
    }
}
