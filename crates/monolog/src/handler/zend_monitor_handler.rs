//! `ZendMonitorHandler`: sends logs to Zend Monitor.
//!
//! Zend Server's `zend_monitor_custom_event()` is the [`ZendMonitor`]
//! trait, which the server gives; without it the constructor fails as
//! PHP's does when the function does not exist. Zend Server documents its
//! `ZEND_MONITOR_EVENT_SEVERITY_*` constants by name only, so they are the
//! [`ZendMonitorSeverity`] enum.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/ZendMonitorHandler.php

use std::fmt;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::missing_extension_exception::missing_extension_exception;
use crate::formatter::NormalizerFormatter;
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, shared};

/// `ZEND_MONITOR_EVENT_SEVERITY_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZendMonitorSeverity {
    /// `ZEND_MONITOR_EVENT_SEVERITY_INFO`.
    Info,
    /// `ZEND_MONITOR_EVENT_SEVERITY_WARNING`.
    Warning,
    /// `ZEND_MONITOR_EVENT_SEVERITY_ERROR`.
    Error,
}

/// Zend Server's `zend_monitor_custom_event($class, $text, $user_data,
/// $severity)`.
pub trait ZendMonitor: Send + Sync {
    /// Creates a custom event.
    fn custom_event(
        &self,
        class: &str,
        text: &str,
        user_data: &PhpArray,
        severity: ZendMonitorSeverity,
    );
}

impl fmt::Debug for dyn ZendMonitor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ZendMonitor")
    }
}

/// `ZendMonitorHandler`: sends logs to Zend Monitor.
#[derive(Debug)]
pub struct ZendMonitorHandler {
    base: AbstractHandler,
    zend_monitor: Box<dyn ZendMonitor>,
}

impl ZendMonitorHandler {
    /// `new ZendMonitorHandler($level, $bubble)`, with Zend Monitor, or
    /// `None` when Zend Server is not there.
    pub fn new(
        zend_monitor: Option<Box<dyn ZendMonitor>>,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        let Some(zend_monitor) = zend_monitor else {
            return Err(missing_extension_exception(
                "You must have Zend Server installed with Zend Monitor enabled in order to use this handler",
            ));
        };
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            zend_monitor,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `toZendMonitorLevel($level)`: Monolog levels to Zend Monitor
    /// levels.
    pub const fn to_zend_monitor_level(level: Level) -> ZendMonitorSeverity {
        match level {
            Level::Debug | Level::Info | Level::Notice => ZendMonitorSeverity::Info,
            Level::Warning => ZendMonitorSeverity::Warning,
            Level::Error | Level::Critical | Level::Alert | Level::Emergency => {
                ZendMonitorSeverity::Error
            }
        }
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

impl AbstractProcessingHandler for ZendMonitorHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(NormalizerFormatter::default()))
    }

    /// `writeZendMonitorCustomEvent($type, $message, $formatted,
    /// $severity)`; a formatted record that is not an array is the
    /// `TypeError` of its typed parameter.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let Value::Array(formatted) = &record.formatted else {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "Monolog\\Handler\\ZendMonitorHandler::writeZendMonitorCustomEvent(): Argument #3 ($formatted) must be of type array, {} given",
                    record.formatted.debug_type()
                ),
                0,
            ));
        };
        self.zend_monitor.custom_event(
            record.level.get_name(),
            &record.message,
            formatted,
            Self::to_zend_monitor_level(record.level),
        );
        Ok(())
    }
}

processing_handler!(ZendMonitorHandler, reset = reset_handler);
