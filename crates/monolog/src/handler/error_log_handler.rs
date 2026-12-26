//! `ErrorLogHandler`: writes records with PHP's `error_log()`.
//!
//! `error_log($message, 0)` in PHP's CLI, without an `error_log` ini
//! file, writes the message and a newline to the standard error. That is
//! the default writer here; [`ErrorLogHandler::with_writer`] takes
//! another, as the tests replace the function.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/ErrorLogHandler.php

use std::fmt;
use std::io::{self, Write};
#[expect(
    clippy::disallowed_types,
    reason = "a PHP object is a handle: the handler and its caller hold the same one"
)]
use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Thrown, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::formatter::LineFormatter;
use crate::{LevelSpec, LogRecord, SharedFormatter, shared};

/// `error_log($message, $messageType)`.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP callable is a handle: copies of the handler share it"
)]
pub type ErrorLogWriter = Arc<dyn Fn(&[u8], i64) + Send + Sync>;

/// `ErrorLogHandler`: one `error_log()` call per record, or per line.
pub struct ErrorLogHandler {
    base: AbstractHandler,
    message_type: i64,
    expand_newlines: bool,
    writer: ErrorLogWriter,
}

impl fmt::Debug for ErrorLogHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ErrorLogHandler")
            .field("base", &self.base)
            .field("message_type", &self.message_type)
            .field("expand_newlines", &self.expand_newlines)
            .finish_non_exhaustive()
    }
}

/// The standard error, as PHP's CLI `error_log()` writes there.
fn stderr_writer(message: &[u8], _message_type: i64) {
    let mut stderr = io::stderr().lock();
    // error_log() reports a failure by returning false; the handler ignores it.
    let _ = stderr.write_all(message);
    let _ = stderr.write_all(b"\n");
}

impl ErrorLogHandler {
    /// `OPERATING_SYSTEM`.
    pub const OPERATING_SYSTEM: i64 = 0;
    /// `SAPI`.
    pub const SAPI: i64 = 4;

    /// `new ErrorLogHandler($messageType, $level, $bubble,
    /// $expandNewlines)`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the PHP constructor's independent flags"
    )]
    pub fn new(
        message_type: i64,
        level: impl Into<LevelSpec>,
        bubble: bool,
        expand_newlines: bool,
    ) -> Result<Self, Thrown> {
        #[expect(
            clippy::disallowed_types,
            reason = "a PHP callable is a handle: copies of the handler share it"
        )]
        let writer: ErrorLogWriter = Arc::new(stderr_writer);
        Self::with_writer(message_type, level, bubble, expand_newlines, writer)
    }

    /// [`Self::new`] with another `error_log()`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the PHP constructor's independent flags"
    )]
    pub fn with_writer(
        message_type: i64,
        level: impl Into<LevelSpec>,
        bubble: bool,
        expand_newlines: bool,
        writer: ErrorLogWriter,
    ) -> Result<Self, Thrown> {
        let base = AbstractHandler::new(level, bubble)?;
        if !Self::get_available_types().contains(&message_type) {
            return Err(Thrown::new(
                "InvalidArgumentException",
                format!("The given message type \"{message_type}\" is not supported"),
                0,
            ));
        }
        Ok(Self {
            base,
            message_type,
            expand_newlines,
            writer,
        })
    }

    /// `getAvailableTypes()`.
    pub const fn get_available_types() -> [i64; 2] {
        [Self::OPERATING_SYSTEM, Self::SAPI]
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `close()`: nothing to close.
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    const fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }
}

impl AbstractProcessingHandler for ErrorLogHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(LineFormatter::new(
            Some("[%datetime%] %channel%.%level_name%: %message% %context% %extra%"),
            None,
        )))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let formatted = ops::to_string(&record.formatted)?;
        if !self.expand_newlines {
            (self.writer)(formatted.as_bytes(), self.message_type);
            return Ok(());
        }
        let split = Pcre::new(br"{[\r\n]+}")
            .map_err(|error| Thrown::new("RuntimeException", error.to_string(), 0))?;
        let bytes = formatted.as_bytes();
        let mut start = 0;
        while let Some(groups) = split.captures_from(bytes, start).map_err(|error| {
            Thrown::new(
                "RuntimeException",
                format!("Failed to preg_split formatted string: {}", error.0),
                0,
            )
        })? {
            let Some((from, to)) = groups[0] else {
                break;
            };
            (self.writer)(&bytes[start..from], self.message_type);
            start = to;
        }
        (self.writer)(&bytes[start..], self.message_type);
        Ok(())
    }
}

processing_handler!(ErrorLogHandler, reset = reset_handler);
