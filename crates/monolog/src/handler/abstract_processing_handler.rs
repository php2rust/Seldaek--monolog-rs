//! `AbstractProcessingHandler`: a handler that processes and formats
//! each record, then writes it.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/AbstractProcessingHandler.php

use php2rs_compatibility_tools::value::Thrown;

use super::AbstractHandler;
use crate::formatter::LineFormatter;
use crate::{LogRecord, SharedFormatter, shared};

/// The abstract methods of `AbstractProcessingHandler`. A handler that
/// implements them gets `handle()` from [`handle_processing`].
pub trait AbstractProcessingHandler: Send + Sync {
    /// The level, bubbling, processors and formatter.
    fn base(&self) -> &AbstractHandler;

    /// `write($record)`: writes the record; `$record->formatted` is set.
    fn write(&self, record: LogRecord) -> Result<(), Thrown>;

    /// `getDefaultFormatter()`: a [`LineFormatter`].
    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(LineFormatter::default()))
    }

    /// `getBubble()`: a handler may override it.
    fn get_bubble(&self) -> bool {
        self.base().get_bubble()
    }

    /// `getFormatter()`.
    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        self.base().get_formatter(|| self.get_default_formatter())
    }

    /// `handleBatch($records)`: each record through `handle()`; a
    /// handler may send them together.
    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        for record in records {
            handle_processing(self, record)?;
        }
        Ok(())
    }

    /// `setFormatter($formatter)`: a handler may check the formatter.
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        self.base().set_formatter(formatter);
        Ok(())
    }
}

/// `AbstractProcessingHandler::handle($record)`: a record the handler
/// takes is processed, formatted and written; the answer is
/// `!getBubble()`.
pub fn handle_processing<H>(handler: &H, record: LogRecord) -> Result<bool, Thrown>
where
    H: AbstractProcessingHandler + ?Sized,
{
    let base = handler.base();
    if !base.is_handling(&record) {
        return Ok(false);
    }
    let mut record = if base.has_processors() {
        base.process_record(record)?
    } else {
        record
    };
    record.formatted = handler.get_formatter()?.format(&record)?;
    handler.write(record)?;
    Ok(!handler.get_bubble())
}

/// `HandlerInterface`, `ProcessableHandlerInterface` and
/// `FormattableHandlerInterface` for a type that implements
/// [`AbstractProcessingHandler`]; `reset` is the given method, and so is
/// `handle`, when the handler overrides `handle()`.
macro_rules! processing_handler {
    ($type:ty,reset = $reset:ident) => {
        impl $crate::handler::HandlerInterface for $type {
            fn is_handling(&self, record: &$crate::LogRecord) -> bool {
                $crate::handler::AbstractProcessingHandler::base(self).is_handling(record)
            }

            fn handle(
                &self,
                record: $crate::LogRecord,
            ) -> Result<bool, php2rs_compatibility_tools::value::Thrown> {
                $crate::handler::handle_processing(self, record)
            }

            fn handle_batch(
                &self,
                records: Vec<$crate::LogRecord>,
            ) -> Result<(), php2rs_compatibility_tools::value::Thrown> {
                $crate::handler::AbstractProcessingHandler::handle_batch(self, records)
            }

            fn close(&self) -> Result<(), php2rs_compatibility_tools::value::Thrown> {
                Self::close(self)
            }

            fn reset(&self) {
                Self::$reset(self);
            }

            fn as_processable(&self) -> Option<&dyn $crate::handler::ProcessableHandlerInterface> {
                Some(self)
            }

            fn as_formattable(&self) -> Option<&dyn $crate::handler::FormattableHandlerInterface> {
                Some(self)
            }
        }

        impl $crate::handler::ProcessableHandlerInterface for $type {
            fn push_processor(&self, processor: $crate::SharedProcessor) {
                $crate::handler::AbstractProcessingHandler::base(self).push_processor(processor);
            }

            fn pop_processor(
                &self,
            ) -> Result<$crate::SharedProcessor, php2rs_compatibility_tools::value::Thrown> {
                $crate::handler::AbstractProcessingHandler::base(self).pop_processor()
            }
        }

        impl $crate::handler::FormattableHandlerInterface for $type {
            fn set_formatter(
                &self,
                formatter: $crate::SharedFormatter,
            ) -> Result<(), php2rs_compatibility_tools::value::Thrown> {
                $crate::handler::AbstractProcessingHandler::set_formatter(self, formatter)
            }

            fn get_formatter(
                &self,
            ) -> Result<$crate::SharedFormatter, php2rs_compatibility_tools::value::Thrown> {
                $crate::handler::AbstractProcessingHandler::get_formatter(self)
            }
        }
    };
    ($type:ty,reset = $reset:ident,handle = $handle:ident) => {
        impl $crate::handler::HandlerInterface for $type {
            fn is_handling(&self, record: &$crate::LogRecord) -> bool {
                $crate::handler::AbstractProcessingHandler::base(self).is_handling(record)
            }

            fn handle(
                &self,
                record: $crate::LogRecord,
            ) -> Result<bool, php2rs_compatibility_tools::value::Thrown> {
                Self::$handle(self, record)
            }

            fn handle_batch(
                &self,
                records: Vec<$crate::LogRecord>,
            ) -> Result<(), php2rs_compatibility_tools::value::Thrown> {
                $crate::handler::AbstractProcessingHandler::handle_batch(self, records)
            }

            fn close(&self) -> Result<(), php2rs_compatibility_tools::value::Thrown> {
                Self::close(self)
            }

            fn reset(&self) {
                Self::$reset(self);
            }

            fn as_processable(&self) -> Option<&dyn $crate::handler::ProcessableHandlerInterface> {
                Some(self)
            }

            fn as_formattable(&self) -> Option<&dyn $crate::handler::FormattableHandlerInterface> {
                Some(self)
            }
        }

        impl $crate::handler::ProcessableHandlerInterface for $type {
            fn push_processor(&self, processor: $crate::SharedProcessor) {
                $crate::handler::AbstractProcessingHandler::base(self).push_processor(processor);
            }

            fn pop_processor(
                &self,
            ) -> Result<$crate::SharedProcessor, php2rs_compatibility_tools::value::Thrown> {
                $crate::handler::AbstractProcessingHandler::base(self).pop_processor()
            }
        }

        impl $crate::handler::FormattableHandlerInterface for $type {
            fn set_formatter(
                &self,
                formatter: $crate::SharedFormatter,
            ) -> Result<(), php2rs_compatibility_tools::value::Thrown> {
                $crate::handler::AbstractProcessingHandler::set_formatter(self, formatter)
            }

            fn get_formatter(
                &self,
            ) -> Result<$crate::SharedFormatter, php2rs_compatibility_tools::value::Thrown> {
                $crate::handler::AbstractProcessingHandler::get_formatter(self)
            }
        }
    };
}

pub(crate) use processing_handler;
