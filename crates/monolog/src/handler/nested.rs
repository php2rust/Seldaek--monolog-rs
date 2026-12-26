//! The nested handler of a wrapper handler: a handler, or a closure that
//! makes one on first use (`Closure|HandlerInterface $handler`).
//!
//! Upstream: none

use std::fmt;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::Thrown;

use super::{HandlerInterface, no_formatter};
use crate::shared::lock;
use crate::{LogRecord, SharedFormatter, SharedHandler};

/// A closure that makes the nested handler.
///
/// PHP's closure is `fn (?LogRecord $record, HandlerInterface $wrapper)`.
/// This one gets the record that needs the handler, if any. PHP throws `RuntimeException` when the
/// closure returns something else than a handler; here its type makes
/// that impossible, and it can fail with any error.
pub type HandlerFactory =
    Box<dyn Fn(Option<&LogRecord>) -> Result<SharedHandler, Thrown> + Send + Sync>;

/// A nested handler, or the closure that makes it.
pub enum Nested {
    /// A handler.
    Handler(SharedHandler),
    /// A closure called once, when the handler is first needed.
    Factory(HandlerFactory),
}

impl Nested {
    /// A closure that makes the handler on first use.
    pub fn factory(
        f: impl Fn(Option<&LogRecord>) -> Result<SharedHandler, Thrown> + Send + Sync + 'static,
    ) -> Self {
        Self::Factory(Box::new(f))
    }
}

impl From<SharedHandler> for Nested {
    fn from(handler: SharedHandler) -> Self {
        Self::Handler(handler)
    }
}

impl fmt::Debug for Nested {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Handler(handler) => f.debug_tuple("Handler").field(&handler.class()).finish(),
            Self::Factory(_) => f.write_str("Factory"),
        }
    }
}

/// The nested handler of a wrapper, made on first use.
#[derive(Debug)]
pub(super) struct NestedHandler(Mutex<Nested>);

impl NestedHandler {
    pub(super) const fn new(nested: Nested) -> Self {
        Self(Mutex::new(nested))
    }

    /// `getHandler($record)`.
    pub(super) fn get(&self, record: Option<&LogRecord>) -> Result<SharedHandler, Thrown> {
        let mut nested = lock(&self.0);
        let handler = match &*nested {
            Nested::Handler(handler) => handler.clone(),
            Nested::Factory(factory) => {
                let handler = factory(record)?;
                *nested = Nested::Handler(handler.clone());
                handler
            }
        };
        drop(nested);
        Ok(handler)
    }
}

/// `setFormatter()` of a wrapper: on the nested handler, or
/// `UnexpectedValueException` when it takes no formatter.
pub(super) fn set_formatter(
    handler: &dyn HandlerInterface,
    formatter: SharedFormatter,
) -> Result<(), Thrown> {
    handler
        .as_formattable()
        .ok_or_else(|| no_formatter(handler))?
        .set_formatter(formatter)
}

/// `getFormatter()` of a wrapper: the nested handler's, or
/// `UnexpectedValueException` when it takes no formatter.
pub(super) fn get_formatter(handler: &dyn HandlerInterface) -> Result<SharedFormatter, Thrown> {
    handler
        .as_formattable()
        .ok_or_else(|| no_formatter(handler))?
        .get_formatter()
}
