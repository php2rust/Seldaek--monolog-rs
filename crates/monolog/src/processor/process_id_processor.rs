//! `ProcessIdProcessor`: adds the process id to `extra.process_id`.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/ProcessIdProcessor.php

use std::process;

use php2rs_compatibility_tools::value::{Thrown, Value};

use super::ProcessorInterface;
use crate::LogRecord;

/// `new ProcessIdProcessor()`: adds the process id to `extra.process_id`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessIdProcessor;

impl ProcessorInterface for ProcessIdProcessor {
    fn process(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        record
            .extra
            .insert("process_id", Value::Int(i64::from(process::id())));
        Ok(record)
    }
}
