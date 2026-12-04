//! Handlers: where records go. A logger passes each record to its
//! handlers in turn until one of them stops the bubbling.
//!
//! Handlers are shared ([`crate::SharedHandler`]) and keep their state
//! behind locks, so every method takes `&self`, as PHP's methods change
//! the object in place.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/HandlerInterface.php src/Monolog/Handler/Handler.php src/Monolog/Handler/ProcessableHandlerInterface.php src/Monolog/Handler/FormattableHandlerInterface.php

mod abstract_handler;
mod abstract_processing_handler;
mod noop_handler;
mod null_handler;
mod stream_handler;
mod test_handler;

use php_value::Thrown;

pub use self::abstract_handler::AbstractHandler;
pub use self::abstract_processing_handler::{AbstractProcessingHandler, handle_processing};
pub use self::noop_handler::NoopHandler;
pub use self::null_handler::NullHandler;
pub use self::stream_handler::{Stream, StreamHandler, StreamHandlerOptions};
pub use self::test_handler::{RecordAssertions, TestHandler};
use crate::{LogRecord, SharedFormatter, SharedProcessor};

/// A handler (`HandlerInterface`), with the defaults of the abstract
/// `Handler` class.
pub trait HandlerInterface: Send + Sync {
    /// `isHandling($record)`: whether `handle()` would take the record.
    /// Only the level is set on a record this is asked about, as
    /// `Logger::isHandling()` builds it before processors run.
    fn is_handling(&self, record: &LogRecord) -> bool;

    /// `handle($record)`: true stops the bubbling to the next handler.
    fn handle(&self, record: LogRecord) -> Result<bool, Thrown>;

    /// `handleBatch($records)`: each record through `handle()`.
    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        for record in records {
            self.handle(record)?;
        }
        Ok(())
    }

    /// `close()`: frees the handler's resources. It may be opened again
    /// by the next `handle()`.
    fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    /// `reset()`, for a handler that implements `ResettableInterface`;
    /// by default nothing happens.
    fn reset(&self) {}

    /// The handler as a `ProcessableHandlerInterface`, if it is one.
    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        None
    }

    /// The handler as a `FormattableHandlerInterface`, if it is one.
    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        None
    }
}

/// A handler that runs processors (`ProcessableHandlerInterface`).
pub trait ProcessableHandlerInterface {
    /// `pushProcessor($callback)`: adds a processor at the top of the
    /// stack.
    fn push_processor(&self, processor: SharedProcessor);

    /// `popProcessor()`: removes the processor at the top of the stack.
    /// An empty stack is a `LogicException`.
    fn pop_processor(&self) -> Result<SharedProcessor, Thrown>;
}

/// A handler that formats records (`FormattableHandlerInterface`).
pub trait FormattableHandlerInterface {
    /// `setFormatter($formatter)`.
    fn set_formatter(&self, formatter: SharedFormatter);

    /// `getFormatter()`: the formatter, the default one if none was set.
    fn get_formatter(&self) -> SharedFormatter;
}
