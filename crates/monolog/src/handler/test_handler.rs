//! `TestHandler`: keeps every record it gets, for tests to inspect.
//!
//! PHP's magic methods (`hasErrorRecords()`, `hasWarningThatContains()`,
//! ...) are the generic methods here with the level as an argument:
//! `hasErrorThatContains($m)` is `has_record_that_contains(m, Level::Error)`.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/TestHandler.php

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::regex;
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord};

/// What `hasRecord()` checks: the message, and the context if given.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordAssertions {
    /// `'message'`.
    Message(String),
    /// `['message' => ..., 'context' => ...]`: the context must be
    /// identical (`===`).
    MessageAndContext(String, PhpArray),
}

impl From<&str> for RecordAssertions {
    fn from(message: &str) -> Self {
        Self::Message(message.to_owned())
    }
}

/// Keeps every record it handles.
#[derive(Debug, Default)]
pub struct TestHandler {
    base: AbstractHandler,
    records: Mutex<Records>,
    skip_reset: AtomicBool,
}

#[derive(Debug, Default)]
struct Records {
    all: Vec<LogRecord>,
    by_level: BTreeMap<Level, Vec<LogRecord>>,
}

impl TestHandler {
    /// `new TestHandler($level, $bubble)`: an unknown level is
    /// `Psr\Log\InvalidArgumentException`.
    pub fn new(level: impl Into<LevelSpec>, bubble: bool) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            ..Self::default()
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `getRecords()`.
    pub fn get_records(&self) -> Vec<LogRecord> {
        lock(&self.records).all.clone()
    }

    /// `clear()`.
    pub fn clear(&self) {
        let mut records = lock(&self.records);
        records.all.clear();
        records.by_level.clear();
    }

    /// `reset()`: clears the records, unless `setSkipReset(true)` was
    /// called.
    pub fn reset(&self) {
        if !self.skip_reset.load(Ordering::Relaxed) {
            self.clear();
        }
    }

    /// `setSkipReset($skipReset)`.
    pub fn set_skip_reset(&self, skip_reset: bool) {
        self.skip_reset.store(skip_reset, Ordering::Relaxed);
    }

    /// `hasRecords($level)`.
    pub fn has_records(&self, level: impl Into<LevelSpec>) -> Result<bool, Thrown> {
        let level = level.into().to_level()?;
        Ok(lock(&self.records).by_level.contains_key(&level))
    }

    /// `hasRecord($recordAssertions, $level)`.
    pub fn has_record(&self, assertions: impl Into<RecordAssertions>, level: Level) -> bool {
        let assertions = assertions.into();
        self.has_record_that_passes(
            |record, _| match &assertions {
                RecordAssertions::Message(message) => record.message == *message,
                RecordAssertions::MessageAndContext(message, context) => {
                    record.message == *message
                        && Value::Array(record.context.clone())
                            .identical(&Value::Array(context.clone()))
                }
            },
            level,
        )
    }

    /// `hasRecordThatContains($message, $level)`.
    pub fn has_record_that_contains(&self, message: &str, level: Level) -> bool {
        self.has_record_that_passes(|record, _| record.message.contains(message), level)
    }

    /// `hasRecordThatMatches($regex, $level)`: `regex` is a PHP pattern
    /// with delimiters. PHP's `preg_match()` warns and gives `false` for a
    /// bad pattern (so no match); a pattern this port does not translate
    /// is an error.
    pub fn has_record_that_matches(&self, regex: &str, level: Level) -> Result<bool, Thrown> {
        let pattern = match Pcre::new(regex.as_bytes()) {
            Ok(pattern) => pattern,
            Err(regex::PcreError::Compile(_)) => return Ok(false),
            Err(error) => {
                return Err(Thrown::new("RuntimeException", error.to_string(), 0));
            }
        };
        Ok(self.has_record_that_passes(
            |record, _| pattern.is_match(record.message.as_bytes()).unwrap_or(false),
            level,
        ))
    }

    /// `hasRecordThatPasses($predicate, $level)`: `predicate` gets each
    /// record of the level and its index among them.
    pub fn has_record_that_passes(
        &self,
        predicate: impl Fn(&LogRecord, usize) -> bool,
        level: Level,
    ) -> bool {
        let records = lock(&self.records)
            .by_level
            .get(&level)
            .cloned()
            .unwrap_or_default();
        records
            .iter()
            .enumerate()
            .any(|(index, record)| predicate(record, index))
    }

    /// `close()`: nothing to free.
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    const fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    /// `reset()` as the handler's: PHP's `TestHandler::reset()` does not
    /// call the parent's, so processors are not reset.
    fn reset_handler(&self) {
        self.reset();
    }
}

impl AbstractProcessingHandler for TestHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let mut records = lock(&self.records);
        records
            .by_level
            .entry(record.level)
            .or_default()
            .push(record.clone());
        records.all.push(record);
        drop(records);
        Ok(())
    }
}

processing_handler!(TestHandler, reset = reset_handler);
