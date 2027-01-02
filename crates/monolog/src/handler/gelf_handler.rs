//! `GelfHandler`: sends records to a Graylog2 server with a GELF
//! publisher.
//!
//! PHP takes a graylog2/gelf-php `PublisherInterface`; here it is the
//! `PublisherInterface` of the `php2rs-graylog2-gelf-php` crate, its port.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/GelfHandler.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_graylog2_gelf_php::PublisherInterface;

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::formatter::{GelfMessage, GelfMessageFormatter};
use crate::{LevelSpec, LogRecord, SharedFormatter, shared};

/// `GelfHandler`: sends records to a Graylog2 server with a GELF publisher.
pub struct GelfHandler {
    base: AbstractHandler,
    publisher: Box<dyn PublisherInterface>,
}

impl fmt::Debug for GelfHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GelfHandler")
            .field("base", &self.base)
            .field("publisher", &self.publisher)
            .finish()
    }
}

impl GelfHandler {
    /// `new GelfHandler($publisher, $level, $bubble)`.
    pub fn new(
        publisher: Box<dyn PublisherInterface>,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            publisher,
        })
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

impl AbstractProcessingHandler for GelfHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(GelfMessageFormatter::default()))
    }

    /// A formatted record that is not a GELF message is the `TypeError`
    /// of `publish()`'s typed parameter.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let Some(message) = GelfMessage::of(&record.formatted) else {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "Gelf\\Publisher::publish(): Argument #1 ($message) must be of type Gelf\\MessageInterface, {} given",
                    record.formatted.debug_type()
                ),
                0,
            ));
        };
        self.publisher.publish(&message.0)
    }
}

processing_handler!(GelfHandler, reset = reset_handler);
