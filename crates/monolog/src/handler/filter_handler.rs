//! `FilterHandler`: gives the nested handler only the records of some
//! levels: a range, or a list.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/FilterHandler.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::Thrown;

use super::nested::{self, Nested, NestedHandler};
use super::{
    AbstractHandler, FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
};
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, SharedHandler, SharedProcessor};

/// The levels a [`FilterHandler`] accepts: `$minLevelOrList` and
/// `$maxLevel`.
#[derive(Debug, Clone)]
pub enum AcceptedLevels {
    /// The levels from the first to the second, both included.
    Range(LevelSpec, LevelSpec),
    /// These levels.
    List(Vec<LevelSpec>),
}

impl Default for AcceptedLevels {
    fn default() -> Self {
        Self::Range(Level::Debug.into(), Level::Emergency.into())
    }
}

impl AcceptedLevels {
    /// The levels, by value. `Psr\Log\InvalidArgumentException` for an
    /// unknown level.
    fn resolve(self) -> Result<Vec<i64>, Thrown> {
        Ok(match self {
            Self::List(levels) => {
                let mut values = Vec::new();
                for level in levels {
                    let value = level.to_level()?.value();
                    if !values.contains(&value) {
                        values.push(value);
                    }
                }
                values
            }
            Self::Range(min, max) => {
                let (min, max) = (min.to_level()?, max.to_level()?);
                Level::CASES
                    .into_iter()
                    .filter(|level| level.value() >= min.value() && level.value() <= max.value())
                    .map(Level::value)
                    .collect()
            }
        })
    }
}

/// `new FilterHandler($handler, $minLevelOrList, $maxLevel, $bubble)`: gives
/// the nested handler only the records of some levels: a range, or a list.
#[derive(Debug)]
pub struct FilterHandler {
    handler: NestedHandler,
    /// `$acceptedLevels`: the accepted level values, in the order given.
    accepted_levels: Mutex<Vec<i64>>,
    bubble: bool,
    /// The processors (`ProcessableHandlerTrait`).
    base: AbstractHandler,
}

impl FilterHandler {
    /// `new FilterHandler($handler, $minLevelOrList, $maxLevel, $bubble)`.
    pub fn new(
        handler: impl Into<Nested>,
        levels: AcceptedLevels,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            handler: NestedHandler::new(handler.into()),
            accepted_levels: Mutex::new(levels.resolve()?),
            bubble,
            base: AbstractHandler::default(),
        })
    }

    /// `getAcceptedLevels()`.
    pub fn get_accepted_levels(&self) -> Vec<Level> {
        lock(&self.accepted_levels)
            .iter()
            .filter_map(|&value| Level::try_from_value(value))
            .collect()
    }

    /// `setAcceptedLevels($minLevelOrList, $maxLevel)`.
    pub fn set_accepted_levels(&self, levels: AcceptedLevels) -> Result<&Self, Thrown> {
        *lock(&self.accepted_levels) = levels.resolve()?;
        Ok(self)
    }

    /// `getHandler($record)`: the nested handler, made by its closure on
    /// first use.
    pub fn get_handler(&self, record: Option<&LogRecord>) -> Result<SharedHandler, Thrown> {
        self.handler.get(record)
    }
}

impl HandlerInterface for FilterHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        lock(&self.accepted_levels).contains(&record.level.value())
    }

    fn handle(&self, mut record: LogRecord) -> Result<bool, Thrown> {
        if !self.is_handling(&record) {
            return Ok(false);
        }
        if self.base.has_processors() {
            record = self.base.process_record(record)?;
        }
        self.get_handler(Some(&record))?.handle(record)?;
        Ok(!self.bubble)
    }

    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        let mut filtered = Vec::with_capacity(records.len());
        for record in records {
            if self.is_handling(&record) {
                filtered.push(if self.base.has_processors() {
                    self.base.process_record(record)?
                } else {
                    record
                });
            }
        }
        let Some(last) = filtered.last() else {
            return Ok(());
        };
        self.get_handler(Some(last))?.handle_batch(filtered)
    }

    fn reset(&self) {
        self.base.reset_processors();
        // PHP lets the closure's error go to the caller; reset() returns
        // nothing here.
        if let Ok(handler) = self.get_handler(None) {
            handler.reset();
        }
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        Some(self)
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        Some(self)
    }
}

impl ProcessableHandlerInterface for FilterHandler {
    fn push_processor(&self, processor: SharedProcessor) {
        self.base.push_processor(processor);
    }

    fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        self.base.pop_processor()
    }
}

impl FormattableHandlerInterface for FilterHandler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        nested::set_formatter(&*self.get_handler(None)?, formatter)
    }

    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        nested::get_formatter(&*self.get_handler(None)?)
    }
}
