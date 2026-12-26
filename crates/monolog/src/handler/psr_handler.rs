//! `PsrHandler`: passes records to a PSR-3 logger.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/PsrHandler.php

use std::fmt;
#[expect(
    clippy::disallowed_types,
    reason = "a PHP object is a handle: the handler and its caller hold the same one"
)]
use std::sync::Arc;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, ops};
use php2rs_php_fig_log::{Context, ContextValue, LoggerInterface};

use super::{AbstractHandler, FormattableHandlerInterface, HandlerInterface};
use crate::shared::lock;
use crate::{LevelSpec, LogRecord, SharedFormatter, utils};

/// The PSR-3 logger, shared as PHP shares the object.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP logger object is a handle: the handler and its caller hold the same one"
)]
pub type SharedLogger = Arc<dyn LoggerInterface>;

/// `PsrHandler`: logs each record it takes to a PSR-3 logger, with the
/// formatted record as the message when a formatter is set.
pub struct PsrHandler {
    base: AbstractHandler,
    logger: SharedLogger,
    formatter: Mutex<Option<SharedFormatter>>,
    include_extra: bool,
}

impl fmt::Debug for PsrHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PsrHandler")
            .field("base", &self.base)
            .field("include_extra", &self.include_extra)
            .finish_non_exhaustive()
    }
}

impl PsrHandler {
    /// `new PsrHandler($logger, $level, $bubble, $includeExtra)`. With
    /// `include_extra`, the extra data goes in the context too (the
    /// context wins).
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the PHP constructor's independent flags"
    )]
    pub fn new(
        logger: SharedLogger,
        level: impl Into<LevelSpec>,
        bubble: bool,
        include_extra: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            logger,
            formatter: Mutex::new(None),
            include_extra,
        })
    }

    /// The level and bubbling.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }
}

/// A PHP array as a PSR-3 context.
fn to_context(array: &PhpArray) -> Context {
    array
        .iter()
        .map(|(key, value)| {
            let key = match key {
                Key::Int(i) => i.to_string(),
                Key::Str(_) => String::from_utf8_lossy(&key.bytes()).into_owned(),
            };
            (key, ContextValue::Value(value.clone()))
        })
        .collect()
}

impl HandlerInterface for PsrHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.base.is_handling(record)
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        if !self.is_handling(&record) {
            return Ok(false);
        }
        let formatter = lock(&self.formatter).clone();
        let message = match formatter {
            Some(formatter) => ops::to_string(&formatter.format(&record)?)?
                .to_string_lossy()
                .into_owned(),
            None => record.message.clone(),
        };
        let context = if self.include_extra {
            utils::array_merge(&record.extra, &record.context)
        } else {
            record.context.clone()
        };
        self.logger.log(
            record.level.to_psr_log_level(),
            &message,
            to_context(&context),
        );
        Ok(!self.base.get_bubble())
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        Some(self)
    }
}

impl FormattableHandlerInterface for PsrHandler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        *lock(&self.formatter) = Some(formatter);
        Ok(())
    }

    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        lock(&self.formatter).clone().ok_or_else(|| {
            Thrown::new(
                "LogicException",
                "No formatter has been set and this handler does not have a default formatter",
                0,
            )
        })
    }
}
