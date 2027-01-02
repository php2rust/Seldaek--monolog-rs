//! `NewRelicHandler`: records a log on a New Relic application.
//! Enabling New Relic High Security mode may prevent capture of useful
//! information.
//!
//! This handler requires a `NormalizerFormatter` to function and expects
//! an array in `$record->formatted`. The newrelic extension's functions
//! are the [`NewRelicAgent`] trait, which the application gives; without
//! one, `write()` fails as PHP's does when the extension is not loaded.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/NewRelicHandler.php

use std::fmt;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::missing_extension_exception::missing_extension_exception;
use crate::formatter::NormalizerFormatter;
use crate::throwable::ThrowableObject;
use crate::utils::json_encode;
use crate::{LevelSpec, LogRecord, SharedFormatter, shared};

/// The newrelic extension's functions that the handler calls.
pub trait NewRelicAgent: Send + Sync {
    /// `newrelic_notice_error($message[, $exception])`.
    fn notice_error(&self, message: &str, exception: Option<&Value>);

    /// `newrelic_set_appname($name)`.
    fn set_appname(&self, name: &str);

    /// `newrelic_name_transaction($name)`.
    fn name_transaction(&self, name: &str);

    /// `newrelic_add_custom_parameter($key, $value)`: `value` is null or
    /// a scalar.
    fn add_custom_parameter(&self, key: &str, value: &Value);
}

impl fmt::Debug for dyn NewRelicAgent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NewRelicAgent")
    }
}

/// `NewRelicHandler`'s options after the level and bubbling.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewRelicOptions {
    /// Name of the New Relic application that will receive logs from this
    /// handler.
    pub app_name: Option<String>,
    /// Some context and extra data is passed into the handler as arrays of
    /// values. Do we send them as is (useful if we are using the API), or
    /// explode them for display on the `NewRelic` RPM website?
    pub explode_arrays: bool,
    /// Name of the current transaction.
    pub transaction_name: Option<String>,
}

/// `NewRelicHandler`: records a log on a New Relic application. Enabling New
/// Relic High Security mode may prevent capture of useful information.
#[derive(Debug)]
pub struct NewRelicHandler {
    base: AbstractHandler,
    agent: Option<Box<dyn NewRelicAgent>>,
    options: NewRelicOptions,
}

impl NewRelicHandler {
    /// `new NewRelicHandler($level, $bubble, $appName, $explodeArrays,
    /// $transactionName)`, with the newrelic extension's agent, or `None`
    /// when the extension is not loaded. PHP's default level is
    /// `Level::Error`.
    pub fn new(
        agent: Option<Box<dyn NewRelicAgent>>,
        level: impl Into<LevelSpec>,
        bubble: bool,
        options: NewRelicOptions,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            agent,
            options,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `getAppName($context)`: the context's `appname`, else the
    /// handler's.
    fn get_app_name(&self, context: &PhpArray) -> Result<Option<String>, Thrown> {
        context_name(context, "appname", "getAppName")
            .map(|name| name.or_else(|| self.options.app_name.clone()))
    }

    /// `getTransactionName($context)`: the context's `transaction_name`,
    /// else the handler's.
    fn get_transaction_name(&self, context: &PhpArray) -> Result<Option<String>, Thrown> {
        context_name(context, "transaction_name", "getTransactionName")
            .map(|name| name.or_else(|| self.options.transaction_name.clone()))
    }

    /// `setNewRelicParameter($key, $value)`.
    fn set_new_relic_parameter(
        agent: &dyn NewRelicAgent,
        key: &str,
        value: &Value,
    ) -> Result<(), Thrown> {
        match value {
            Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
                agent.add_custom_parameter(key, value);
            }
            _ => agent.add_custom_parameter(key, &json_encode(value, None, true)?.into()),
        }
        Ok(())
    }

    /// The parameters of `formatted[part]`, prefixed with `part_`.
    fn set_parameters(
        &self,
        agent: &dyn NewRelicAgent,
        part: &str,
        parameters: &PhpArray,
    ) -> Result<(), Thrown> {
        for (key, parameter) in parameters.iter() {
            let key = String::from_utf8_lossy(&key.bytes()).into_owned();
            match parameter {
                Value::Array(values) if self.options.explode_arrays => {
                    for (param_key, param_value) in values.iter() {
                        let param_key = String::from_utf8_lossy(&param_key.bytes()).into_owned();
                        Self::set_new_relic_parameter(
                            agent,
                            &format!("{part}_{key}_{param_key}"),
                            param_value,
                        )?;
                    }
                }
                _ => Self::set_new_relic_parameter(agent, &format!("{part}_{key}"), parameter)?,
            }
        }
        Ok(())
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

/// `$context[$key]` when it is set, as the `?string` return type takes it.
fn context_name(context: &PhpArray, key: &str, method: &str) -> Result<Option<String>, Thrown> {
    match context.get(&Key::from(key)) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(name)) => Ok(Some(name.to_string_lossy().into_owned())),
        Some(other) => Err(Thrown::new(
            "TypeError",
            format!(
                "Monolog\\Handler\\NewRelicHandler::{method}(): Return value must be of type ?string, {} returned",
                other.debug_type()
            ),
            0,
        )),
    }
}

/// Removes `formatted[part][key]` when `formatted[part]` is an array.
fn unset_formatted(formatted: &mut Value, part: &str, key: &str) {
    if let Value::Array(formatted) = formatted
        && let Some(Value::Array(inner)) = formatted.get_mut(&Key::from(part))
    {
        inner.remove(&Key::from(key));
    }
}

/// `formatted[part]` when it is an array.
fn formatted_part<'a>(formatted: &'a Value, part: &str) -> Option<&'a PhpArray> {
    match formatted {
        Value::Array(formatted) => match formatted.get(&Key::from(part)) {
            Some(Value::Array(inner)) => Some(inner),
            _ => None,
        },
        _ => None,
    }
}

impl AbstractProcessingHandler for NewRelicHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(NormalizerFormatter::default()))
    }

    fn write(&self, mut record: LogRecord) -> Result<(), Thrown> {
        let Some(agent) = self.agent.as_deref() else {
            return Err(missing_extension_exception(
                "The newrelic PHP extension is required to use the NewRelicHandler",
            ));
        };

        if let Some(app_name) = self.get_app_name(&record.context)? {
            agent.set_appname(&app_name);
        }

        if let Some(transaction_name) = self.get_transaction_name(&record.context)? {
            agent.name_transaction(&transaction_name);
            unset_formatted(&mut record.formatted, "context", "transaction_name");
        }

        let exception = record
            .context
            .get(&Key::from("exception"))
            .filter(|exception| ThrowableObject::of(exception).is_some());
        if let Some(exception) = exception {
            agent.notice_error(&record.message, Some(exception));
            unset_formatted(&mut record.formatted, "context", "exception");
        } else {
            agent.notice_error(&record.message, None);
        }

        for part in ["context", "extra"] {
            if let Some(parameters) = formatted_part(&record.formatted, part) {
                self.set_parameters(agent, part, parameters)?;
            }
        }
        Ok(())
    }
}

processing_handler!(NewRelicHandler, reset = reset_handler);
