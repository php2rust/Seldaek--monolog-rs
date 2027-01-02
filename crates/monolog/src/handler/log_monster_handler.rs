//! `LogMonsterHandler`: watches the records go by, and complains on close
//! when it saw fewer than it expected.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/LogMonsterHandler.php

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::nested::{self, Nested, NestedHandler};
use super::{
    AbstractHandler, FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
};
use crate::{
    JsonSerializableDateTimeImmutable, Level, LevelSpec, LogRecord, Logger, SharedFormatter,
    SharedHandler, SharedProcessor,
};

/// `LogMonsterHandler`: watches the records go by, and complains on close when
/// it saw fewer than it expected.
#[derive(Debug)]
pub struct LogMonsterHandler {
    /// The processors (PHP's `ProcessableHandlerTrait`).
    base: AbstractHandler,
    handler: NestedHandler,
    hunger: i64,
    anger_level: Level,
    channel: String,
    wants_context_chips: bool,
    eaten: AtomicI64,
    fed: AtomicBool,
}

impl LogMonsterHandler {
    /// `new LogMonsterHandler($handler, $hunger, $angerLevel, $channel,
    /// $wantsContextChips)`: an unknown level is the error of
    /// `Logger::toMonologLevel()`.
    pub fn new(
        handler: impl Into<Nested>,
        hunger: i64,
        anger_level: impl Into<LevelSpec>,
        channel: impl Into<String>,
        wants_context_chips: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::default(),
            handler: NestedHandler::new(handler.into()),
            hunger,
            anger_level: Logger::to_monolog_level(anger_level)?,
            channel: channel.into(),
            wants_context_chips,
            eaten: AtomicI64::new(0),
            fed: AtomicBool::new(false),
        })
    }

    /// `feed()`: the monster stays quiet on close.
    pub fn feed(&self) {
        self.fed.store(true, Ordering::Relaxed);
    }

    /// `getHandler($record)`: the nested handler, made by its closure on
    /// first use.
    pub fn get_handler(&self, record: Option<&LogRecord>) -> Result<SharedHandler, Thrown> {
        self.handler.get(record)
    }

    /// `reset()`, with the errors of the handler's closure.
    pub fn try_reset(&self) -> Result<(), Thrown> {
        self.fed.store(false, Ordering::Relaxed);
        self.eaten.store(0, Ordering::Relaxed);
        self.base.reset_processors();
        self.get_handler(None)?.reset();
        Ok(())
    }
}

impl HandlerInterface for LogMonsterHandler {
    fn is_handling(&self, _record: &LogRecord) -> bool {
        true
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        if !self.wants_context_chips || !record.context.is_empty() {
            self.eaten.fetch_add(1, Ordering::Relaxed);
        }
        // the monster only watches records go by, it never consumes them
        Ok(false)
    }

    fn close(&self) -> Result<(), Thrown> {
        let eaten = self.eaten.load(Ordering::Relaxed);
        if !self.fed.load(Ordering::Relaxed) && eaten < self.hunger {
            let mut context = PhpArray::new();
            context.insert("eaten", Value::Int(eaten));
            context.insert("hunger", Value::Int(self.hunger));
            let mut record = LogRecord::new(
                JsonSerializableDateTimeImmutable::new(true, None),
                self.channel.as_str(),
                self.anger_level,
                format!(
                    "Om nom nom... the log monster is hangry: it only ate {eaten} of {} expected log records",
                    self.hunger
                ),
                context,
            );
            if self.base.has_processors() {
                record = self.base.process_record(record)?;
            }
            self.get_handler(Some(&record))?.handle(record)?;
        }
        self.get_handler(None)?.close()
    }

    fn reset(&self) {
        // PHP lets these errors go to the caller; reset() returns nothing
        // here. `try_reset()` returns them.
        let _ = self.try_reset();
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        Some(self)
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        Some(self)
    }
}

impl ProcessableHandlerInterface for LogMonsterHandler {
    fn push_processor(&self, processor: SharedProcessor) {
        self.base.push_processor(processor);
    }

    fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        self.base.pop_processor()
    }
}

impl FormattableHandlerInterface for LogMonsterHandler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        nested::set_formatter(&*self.get_handler(None)?, formatter)
    }

    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        nested::get_formatter(&*self.get_handler(None)?)
    }
}
