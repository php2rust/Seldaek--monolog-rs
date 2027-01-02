//! `PhpConsole\PsrLogger`: a PSR-3 logger that sends to PHP Console.
//! Notice, info and debug records are debug messages; the others are
//! errors, or the exception of the context.
//!
//! A Rust error in the context (`ContextValue::Exception`) is an
//! exception object of class `Exception`, or of the class of a
//! [`Thrown`], with its `source()` chain as previous exceptions.
//!
//! Upstream: php-console/php-console src/PhpConsole/PsrLogger.php

use std::error::Error;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use php2rs_php_fig_log::{Context, ContextValue, LogLevel, LoggerInterface};

use crate::connector::{Connector, SharedConnector, SharedDumper, lock};
use crate::dispatcher::IgnoreTraceCalls;
use crate::php::text;

/// `PsrLogger::$debugLevels`: the tags of debug messages.
pub const fn debug_level(level: LogLevel) -> Option<&'static str> {
    match level {
        LogLevel::Notice => Some("notice"),
        LogLevel::Info => Some("info"),
        LogLevel::Debug => Some("debug"),
        _ => None,
    }
}

/// `PsrLogger::$errorsLevels`: the codes of error messages.
pub const fn error_level(level: LogLevel) -> Option<&'static str> {
    match level {
        LogLevel::Emergency => Some("PSR_EMERGENCY"),
        LogLevel::Alert => Some("PSR_ALERT"),
        LogLevel::Critical => Some("PSR_CRITICAL"),
        LogLevel::Error => Some("PSR_ERROR"),
        LogLevel::Warning => Some("PSR_WARNING"),
        _ => None,
    }
}

/// `PsrLogger`: a PSR-3 logger that sends to PHP Console. Notice, info and
/// debug records are debug messages; the others are errors, or the exception of
/// the context.
#[derive(Debug)]
pub struct PsrLogger {
    connector: SharedConnector,
    context_dumper: SharedDumper,
    ignore_trace_calls: IgnoreTraceCalls,
}

impl PsrLogger {
    /// `new PsrLogger($connector, $contextDumper, $ignoreTraceCalls)`:
    /// `Connector::getInstance()` and its dumper by default; PHP ignores
    /// one call by default.
    pub fn new(
        connector: Option<SharedConnector>,
        context_dumper: Option<SharedDumper>,
        ignore_trace_calls: IgnoreTraceCalls,
    ) -> Result<Self, Thrown> {
        let connector = match connector {
            Some(connector) => connector,
            None => Connector::get_instance()?,
        };
        let context_dumper = context_dumper.unwrap_or_else(|| connector.get_dumper());
        Ok(Self {
            connector,
            context_dumper,
            ignore_trace_calls,
        })
    }

    /// `fetchMessageContext($message, $context)`: `{key}` placeholders
    /// replaced by the dumped context values.
    fn fetch_message_context(&self, message: &str, context: &[(String, Value)]) -> String {
        let dumper = lock(&self.context_dumper).clone();
        let replacements: Vec<(String, String)> = context
            .iter()
            .map(|(key, value)| {
                let dumped_value = dumper.dump(value);
                let replacement = match dumped_value {
                    Value::Array(_) => "Array".to_owned(),
                    other => text(&other).to_string_lossy().into_owned(),
                };
                (format!("{{{key}}}"), replacement)
            })
            .collect();
        strtr(message, &replacements)
    }
}

impl LoggerInterface for PsrLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        let context: Vec<(String, Value)> = context
            .into_iter()
            .map(|(key, value)| {
                let value = match value {
                    ContextValue::String(string) => Value::from(string),
                    ContextValue::Exception(error) => ErrorObject::from_error(&*error).object(),
                    ContextValue::Value(value) => value,
                };
                (key, value)
            })
            .collect();
        let message = self.fetch_message_context(message, &context);
        if let Some(tag) = debug_level(level) {
            self.connector.get_debug_dispatcher().dispatch_debug(
                &message.into(),
                &tag.into(),
                &self.ignore_trace_calls,
            );
        } else if let Some(code) = error_level(level) {
            let exception = context.iter().find_map(|(key, value)| match value {
                Value::Object(object) if key == "exception" && object.instance_of("Throwable") => {
                    Some(value)
                }
                _ => None,
            });
            match exception {
                Some(exception) => self
                    .connector
                    .get_errors_dispatcher()
                    .dispatch_exception(exception),
                None => self.connector.get_errors_dispatcher().dispatch_error(
                    &code.into(),
                    &message.into(),
                    None,
                    None,
                    &self.ignore_trace_calls,
                ),
            }
        }
    }
}

/// `strtr($string, $replacements)`: the longest match first, each part of
/// the text replaced once.
fn strtr(string: &str, replacements: &[(String, String)]) -> String {
    let mut out = String::new();
    let mut rest = string;
    'outer: while !rest.is_empty() {
        let mut best: Option<&(String, String)> = None;
        for pair in replacements {
            if !pair.0.is_empty()
                && rest.starts_with(pair.0.as_str())
                && best.is_none_or(|best| pair.0.len() > best.0.len())
            {
                best = Some(pair);
            }
        }
        if let Some((from, to)) = best {
            out.push_str(to);
            rest = &rest[from.len()..];
            continue 'outer;
        }
        let mut chars = rest.chars();
        if let Some(c) = chars.next() {
            out.push(c);
        }
        rest = chars.as_str();
    }
    out
}

/// A Rust error as a PHP exception object.
pub fn error_object(error: &(dyn Error + 'static)) -> Value {
    ErrorObject::from_error(error).object()
}

/// [`error_object`]'s object.
#[derive(Debug, Clone)]
struct ErrorObject {
    class: String,
    message: PhpString,
    code: i64,
    previous: Option<Box<Self>>,
}

impl ErrorObject {
    fn from_error(error: &(dyn Error + 'static)) -> Self {
        let (class, message, code) = error.downcast_ref::<Thrown>().map_or_else(
            || ("Exception".to_owned(), error.to_string().into(), 0),
            |thrown| (thrown.class.clone(), thrown.message.clone(), thrown.code),
        );
        Self {
            class,
            message,
            code,
            previous: error
                .source()
                .map(|source| Box::new(Self::from_error(source))),
        }
    }

    fn object(self) -> Value {
        Value::new_object(self)
    }
}

impl PhpObject for ErrorObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case("Throwable") || class.eq_ignore_ascii_case(&self.class)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => Value::String(self.message.clone()),
            "getcode" => Value::Int(self.code),
            "getfile" => "".into(),
            "getline" => Value::Int(0),
            "gettrace" => Value::Array(PhpArray::new()),
            "getprevious" => self
                .previous
                .as_deref()
                .map_or(Value::Null, |previous| previous.clone().object()),
            _ => return None,
        }))
    }
}
