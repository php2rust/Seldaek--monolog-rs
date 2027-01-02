//! `Registry`: a global list of loggers, by name.
//!
//! PHP's `Registry::$loggers` is a static array; here it is a static
//! list behind a lock, shared by all threads. PHP's `__callStatic()`
//! (`Registry::app()`) has no Rust form: call [`Registry::get_instance`].
//!
//! Upstream: monolog/monolog src/Monolog/Registry.php

#[expect(
    clippy::disallowed_types,
    reason = "a PHP logger object is a handle: the registry and its caller hold the same one"
)]
use std::sync::Arc;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::Thrown;

use crate::Logger;
use crate::shared::lock;

/// A logger, shared as PHP shares the object.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP logger object is a handle: the registry and its caller hold the same one"
)]
pub type SharedMonologLogger = Arc<Logger>;

/// The `$logger` argument of `hasLogger()` and `removeLogger()`: a
/// logger instance or a name.
#[derive(Debug, Clone, Copy)]
pub enum LoggerRef<'a> {
    /// A `Logger` instance, found by identity.
    Instance(&'a SharedMonologLogger),
    /// A name.
    Name(&'a str),
}

impl<'a> From<&'a SharedMonologLogger> for LoggerRef<'a> {
    fn from(logger: &'a SharedMonologLogger) -> Self {
        Self::Instance(logger)
    }
}

impl<'a> From<&'a str> for LoggerRef<'a> {
    fn from(name: &'a str) -> Self {
        Self::Name(name)
    }
}

/// `Registry::$loggers`, in the order PHP's array keeps them.
static LOGGERS: Mutex<Vec<(String, SharedMonologLogger)>> = Mutex::new(Vec::new());

/// `Monolog\Registry`: a global list of loggers, by name.
#[derive(Debug, Clone, Copy)]
pub struct Registry;

impl Registry {
    /// `addLogger($logger, $name, $overwrite)`. The name is the
    /// logger's own when `None`.
    pub fn add_logger(
        logger: SharedMonologLogger,
        name: Option<&str>,
        overwrite: bool,
    ) -> Result<(), Thrown> {
        let name = name.unwrap_or_else(|| logger.get_name()).to_owned();
        let mut loggers = lock(&LOGGERS);
        if let Some(index) = loggers.iter().position(|(key, _)| *key == name) {
            if !overwrite {
                return Err(Thrown::new(
                    "InvalidArgumentException",
                    "Logger with the given name already exists",
                    0,
                ));
            }
            loggers[index].1 = logger;
        } else {
            loggers.push((name, logger));
        }
        drop(loggers);
        Ok(())
    }

    /// `hasLogger($logger)`.
    pub fn has_logger<'a>(logger: impl Into<LoggerRef<'a>>) -> bool {
        let logger = logger.into();
        lock(&LOGGERS)
            .iter()
            .any(|(name, registered)| Self::matches(logger, name, registered))
    }

    /// `removeLogger($logger)`: an instance is removed from the first
    /// name it is under.
    pub fn remove_logger<'a>(logger: impl Into<LoggerRef<'a>>) {
        let logger = logger.into();
        let mut loggers = lock(&LOGGERS);
        if let Some(index) = loggers
            .iter()
            .position(|(name, registered)| Self::matches(logger, name, registered))
        {
            loggers.remove(index);
        }
    }

    /// `clear()`.
    pub fn clear() {
        lock(&LOGGERS).clear();
    }

    /// `getInstance($name)`.
    pub fn get_instance(name: &str) -> Result<SharedMonologLogger, Thrown> {
        lock(&LOGGERS)
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, logger)| logger.clone())
            .ok_or_else(|| {
                Thrown::new(
                    "InvalidArgumentException",
                    format!("Requested \"{name}\" logger instance is not in the registry"),
                    0,
                )
            })
    }

    fn matches(logger: LoggerRef<'_>, name: &str, registered: &SharedMonologLogger) -> bool {
        match logger {
            LoggerRef::Instance(instance) => SharedMonologLogger::ptr_eq(instance, registered),
            LoggerRef::Name(wanted) => wanted == name,
        }
    }
}
