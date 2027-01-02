//! `SamplingHandler`: passes on one record in `factor`, picked at random.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/SamplingHandler.php

use php2rs_compatibility_tools::value::Thrown;

use super::nested::{self, Nested, NestedHandler};
use super::{
    AbstractHandler, FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
};
use crate::{LogRecord, SharedFormatter, SharedHandler, SharedProcessor};

/// `new SamplingHandler($handler, $factor)`: passes on one record in `factor`,
/// picked at random.
#[derive(Debug)]
pub struct SamplingHandler {
    base: AbstractHandler,
    handler: NestedHandler,
    factor: i64,
}

impl SamplingHandler {
    /// `new SamplingHandler($handler, $factor)`.
    pub fn new(handler: impl Into<Nested>, factor: i64) -> Self {
        Self {
            base: AbstractHandler::default(),
            handler: NestedHandler::new(handler.into()),
            factor,
        }
    }

    /// `getHandler($record)`: the nested handler, made by its closure on
    /// first use.
    pub fn get_handler(&self, record: Option<&LogRecord>) -> Result<SharedHandler, Thrown> {
        self.handler.get(record)
    }
}

/// `mt_rand(1, $max)`, from the system's random source.
fn mt_rand(max: i64) -> Result<i64, Thrown> {
    if max < 1 {
        return Err(Thrown::new(
            "ValueError",
            "mt_rand(): Argument #2 ($max) must be greater than or equal to argument #1 ($min)",
            0,
        ));
    }
    let random =
        getrandom::u64().map_err(|e| Thrown::new("Random\\RandomException", e.to_string(), 0))?;
    let max = max.unsigned_abs();
    Ok(i64::try_from(random % max).unwrap_or(0) + 1)
}

impl HandlerInterface for SamplingHandler {
    /// The nested handler's answer. PHP lets an error of the closure that
    /// makes the handler go to the caller; here the record is not
    /// handled.
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.get_handler(Some(record))
            .is_ok_and(|handler| handler.is_handling(record))
    }

    fn handle(&self, mut record: LogRecord) -> Result<bool, Thrown> {
        if self.is_handling(&record) && mt_rand(self.factor)? == 1 {
            if self.base.has_processors() {
                record = self.base.process_record(record)?;
            }
            self.get_handler(Some(&record))?.handle(record)?;
        }
        Ok(!self.base.get_bubble())
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        Some(self)
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        Some(self)
    }
}

impl ProcessableHandlerInterface for SamplingHandler {
    fn push_processor(&self, processor: SharedProcessor) {
        self.base.push_processor(processor);
    }

    fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        self.base.pop_processor()
    }
}

impl FormattableHandlerInterface for SamplingHandler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        nested::set_formatter(&*self.get_handler(None)?, formatter)
    }

    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        nested::get_formatter(&*self.get_handler(None)?)
    }
}
