//! `GroupHandler` and its two variants: they forward each record to
//! several handlers.
//!
//! - [`GroupHandler`] gives the record to every handler; an error stops it.
//! - [`WhatFailureGroupHandler`] gives the record to every handler and
//!   ignores their errors.
//! - [`FallbackGroupHandler`] gives the record to the handlers in order
//!   until one takes it without an error.
//!
//! PHP's constructor checks that each element is a `HandlerInterface`;
//! the Rust type of the list does that.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/GroupHandler.php src/Monolog/Handler/WhatFailureGroupHandler.php src/Monolog/Handler/FallbackGroupHandler.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

use super::{AbstractHandler, HandlerInterface, ProcessableHandlerInterface};
use crate::{LogRecord, SharedFormatter, SharedHandler, SharedProcessor};

/// What a group does when one of its handlers fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OnError {
    /// `GroupHandler`: the error goes to the caller.
    Throw,
    /// `WhatFailureGroupHandler`: the error is ignored.
    Ignore,
    /// `FallbackGroupHandler`: the next handler is tried; the first that
    /// takes the record ends the loop.
    Fallback,
}

/// The state the three group handlers share.
struct Group {
    handlers: Vec<SharedHandler>,
    bubble: bool,
    /// The processors (`ProcessableHandlerTrait`).
    base: AbstractHandler,
    on_error: OnError,
}

impl fmt::Debug for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Group")
            .field("handlers", &self.handlers.len())
            .field("bubble", &self.bubble)
            .field("on_error", &self.on_error)
            .finish_non_exhaustive()
    }
}

impl Group {
    fn new(handlers: Vec<SharedHandler>, bubble: bool, on_error: OnError) -> Self {
        Self {
            handlers,
            bubble,
            base: AbstractHandler::default(),
            on_error,
        }
    }

    fn is_handling(&self, record: &LogRecord) -> bool {
        self.handlers
            .iter()
            .any(|handler| handler.is_handling(record))
    }

    /// Runs `call` on each handler as `on_error` says.
    fn each(&self, call: impl Fn(&SharedHandler) -> Result<(), Thrown>) -> Result<(), Thrown> {
        for handler in &self.handlers {
            if let (Err(e), OnError::Throw) = (call(handler), self.on_error) {
                return Err(e);
            }
        }
        Ok(())
    }

    fn handle(&self, mut record: LogRecord) -> Result<bool, Thrown> {
        if self.base.has_processors() {
            record = self.base.process_record(record)?;
        }
        if self.on_error == OnError::Fallback {
            for handler in &self.handlers {
                if handler.is_handling(&record) && handler.handle(record.clone()).is_ok() {
                    break;
                }
            }
        } else {
            self.each(|handler| handler.handle(record.clone()).map(drop))?;
        }
        Ok(!self.bubble)
    }

    fn handle_batch(&self, mut records: Vec<LogRecord>) -> Result<(), Thrown> {
        if self.base.has_processors() {
            records = records
                .into_iter()
                .map(|record| self.base.process_record(record))
                .collect::<Result<_, _>>()?;
        }
        if self.on_error == OnError::Fallback {
            self.handle_batch_with_fallback(records);
            return Ok(());
        }
        self.each(|handler| handler.handle_batch(records.clone()))
    }

    /// `FallbackGroupHandler::handleBatch()`: each handler gets the records
    /// that it handles and that no handler before it took.
    fn handle_batch_with_fallback(&self, mut records: Vec<LogRecord>) {
        for handler in &self.handlers {
            let (batch, others): (Vec<_>, Vec<_>) = records
                .iter()
                .cloned()
                .partition(|record| handler.is_handling(record));
            if !batch.is_empty() && handler.handle_batch(batch).is_ok() {
                records = others;
                if records.is_empty() {
                    break;
                }
            }
        }
    }

    fn reset(&self) {
        self.base.reset_processors();
        for handler in &self.handlers {
            handler.reset();
        }
    }

    fn close(&self) -> Result<(), Thrown> {
        for handler in &self.handlers {
            if let (Err(e), OnError::Throw | OnError::Fallback) = (handler.close(), self.on_error) {
                return Err(e);
            }
        }
        Ok(())
    }

    /// `setFormatter($formatter)`: on each handler that takes a
    /// formatter.
    fn set_formatter(&self, formatter: &SharedFormatter) -> Result<(), Thrown> {
        for handler in &self.handlers {
            if let Some(formattable) = handler.as_formattable() {
                formattable.set_formatter(formatter.clone())?;
            }
        }
        Ok(())
    }
}

macro_rules! group_handler {
    ($(#[$doc:meta])* $name:ident, $on_error:expr) => {
        $(#[$doc])*
        #[derive(Debug)]
        pub struct $name(Group);

        impl $name {
            /// `new ...($handlers, $bubble)`.
            pub fn new(handlers: Vec<SharedHandler>, bubble: bool) -> Self {
                Self(Group::new(handlers, bubble, $on_error))
            }

            /// `setFormatter($formatter)`: sets it on each handler of the
            /// group that takes a formatter.
            pub fn set_formatter(&self, formatter: &SharedFormatter) -> Result<&Self, Thrown> {
                self.0.set_formatter(formatter)?;
                Ok(self)
            }
        }

        impl HandlerInterface for $name {
            fn is_handling(&self, record: &LogRecord) -> bool {
                self.0.is_handling(record)
            }

            fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
                self.0.handle(record)
            }

            fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
                self.0.handle_batch(records)
            }

            fn close(&self) -> Result<(), Thrown> {
                self.0.close()
            }

            fn reset(&self) {
                self.0.reset();
            }

            fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
                Some(self)
            }
        }

        impl ProcessableHandlerInterface for $name {
            fn push_processor(&self, processor: SharedProcessor) {
                self.0.base.push_processor(processor);
            }

            fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
                self.0.base.pop_processor()
            }
        }
    };
}

group_handler!(
    /// `new GroupHandler($handlers, $bubble)`.
    GroupHandler,
    OnError::Throw
);

group_handler!(
    /// `new WhatFailureGroupHandler($handlers, $bubble)`: the errors of
    /// the handlers are ignored.
    WhatFailureGroupHandler,
    OnError::Ignore
);

group_handler!(
    /// `new FallbackGroupHandler($handlers, $bubble)`: the handlers are
    /// tried in order until one that handles the record's level takes it
    /// without an error.
    FallbackGroupHandler,
    OnError::Fallback
);
