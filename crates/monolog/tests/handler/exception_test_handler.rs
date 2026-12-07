//! ExceptionTestHandler.php at monolog/monolog d7059e4c. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/ExceptionTestHandler.php

use monolog::handler::{
    AbstractHandler, AbstractProcessingHandler, HandlerInterface, ProcessableHandlerInterface,
    handle_processing,
};
use monolog::{LogRecord, SharedProcessor};
use php_value::Thrown;

/// `ExceptionTestHandler`: a `TestHandler` whose `write()` throws, so it
/// never keeps a record.
#[derive(Debug, Default)]
pub struct ExceptionTestHandler {
    base: AbstractHandler,
}

impl ExceptionTestHandler {
    /// `getRecords()`: always empty.
    #[expect(clippy::unused_self, reason = "TestHandler::getRecords() is a method")]
    pub const fn get_records(&self) -> Vec<LogRecord> {
        Vec::new()
    }
}

impl AbstractProcessingHandler for ExceptionTestHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn write(&self, _: LogRecord) -> Result<(), Thrown> {
        Err(Thrown::new("Exception", "ExceptionTestHandler::handle", 0))
    }
}

impl HandlerInterface for ExceptionTestHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.base.is_handling(record)
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        handle_processing(self, record)
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        Some(self)
    }
}

impl ProcessableHandlerInterface for ExceptionTestHandler {
    fn push_processor(&self, processor: SharedProcessor) {
        self.base.push_processor(processor);
    }

    fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        self.base.pop_processor()
    }
}
