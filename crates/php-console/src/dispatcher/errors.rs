//! `PhpConsole\Dispatcher\Errors`: sends errors and exceptions to the
//! client.
//!
//! An exception is a PHP object value: its `getMessage()`, `getCode()`,
//! `getFile()`, `getLine()`, `getTrace()` and `getPrevious()` methods
//! give its data.
//!
//! Upstream: php-console/php-console src/PhpConsole/Dispatcher/Errors.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, numeric};

use super::{Backtrace, Base, IgnoreTraceCalls, fetch_trace};
use crate::connector::{Connector, ErrorMessage, Message, SharedDumper, lock};
use crate::php::text;

/// `Errors::$errorsConstantsNames`, with PHP's values.
const ERRORS_CONSTANTS: [(i64, &str); 15] = [
    (2048, "E_STRICT"),
    (8192, "E_DEPRECATED"),
    (4096, "E_RECOVERABLE_ERROR"),
    (8, "E_NOTICE"),
    (2, "E_WARNING"),
    (1, "E_ERROR"),
    (4, "E_PARSE"),
    (16384, "E_USER_DEPRECATED"),
    (1024, "E_USER_NOTICE"),
    (512, "E_USER_WARNING"),
    (256, "E_USER_ERROR"),
    (32, "E_CORE_WARNING"),
    (16, "E_CORE_ERROR"),
    (64, "E_COMPILE_ERROR"),
    (128, "E_COMPILE_WARNING"),
];

/// `Errors`: sends errors and exceptions to the client.
#[derive(Debug)]
pub struct Errors {
    base: Base,
    ignore_repeated_source: AtomicBool,
    dispatch_previous_exceptions: AtomicBool,
    sent_messages: Mutex<Vec<ErrorMessage>>,
}

impl Errors {
    /// `new Errors($connector, $dumper)`.
    pub fn new(connector: Weak<Connector>, dumper: SharedDumper) -> Self {
        Self {
            base: Base::new(connector, dumper),
            ignore_repeated_source: AtomicBool::new(true),
            dispatch_previous_exceptions: AtomicBool::new(true),
            sent_messages: Mutex::new(Vec::new()),
        }
    }

    /// Sets `$ignoreRepeatedSource`: ignore errors from the same file,
    /// line and class.
    pub fn set_ignore_repeated_source(&self, ignore: bool) {
        self.ignore_repeated_source.store(ignore, Ordering::Relaxed);
    }

    /// Sets `$dispatchPreviousExceptions`.
    pub fn set_dispatch_previous_exceptions(&self, dispatch: bool) {
        self.dispatch_previous_exceptions
            .store(dispatch, Ordering::Relaxed);
    }

    /// `setDumper($dumper)`.
    pub fn set_dumper(&self, dumper: SharedDumper) {
        self.base.set_dumper(dumper);
    }

    /// Sets the function that stands for `debug_backtrace()`.
    pub fn set_backtrace(&self, backtrace: Backtrace) {
        self.base.set_backtrace(backtrace);
    }

    /// `isActive()`.
    pub fn is_active(&self) -> bool {
        self.base.is_active()
    }

    /// `dispatchError($code, $text, $file, $line, $ignoreTraceCalls)`.
    pub fn dispatch_error(
        &self,
        code: &Value,
        text: &Value,
        file: Option<&str>,
        line: Option<i64>,
        ignore_trace_calls: &IgnoreTraceCalls,
    ) {
        if self.is_active() {
            let mut message = ErrorMessage {
                code: code.clone(),
                class: get_error_type_by_code(code),
                data: self.base.dump(text),
                file: file.map(str::to_owned),
                line,
                trace: None,
            };
            let ignore = match ignore_trace_calls {
                IgnoreTraceCalls::Number(number) => Some(IgnoreTraceCalls::Number(number + 1)),
                IgnoreTraceCalls::ClassPrefixes(prefixes) => {
                    Some(IgnoreTraceCalls::ClassPrefixes(prefixes.clone()))
                }
                IgnoreTraceCalls::NoTrace => None,
            };
            if let Some(ignore) = ignore {
                let mut file = message.file.clone();
                let mut line = message.line;
                message.trace = Some(fetch_trace(
                    &self.base.backtrace(),
                    &mut file,
                    &mut line,
                    &ignore,
                ));
            }
            self.send_message(message);
        }
    }

    /// `dispatchException($exception)`: the previous exceptions first.
    pub fn dispatch_exception(&self, exception: &Value) {
        if !self.is_active() {
            return;
        }
        let previous = call(exception, "getPrevious");
        if self.dispatch_previous_exceptions.load(Ordering::Relaxed)
            && matches!(previous, Value::Object(_))
        {
            self.dispatch_exception(&previous);
        }
        let class = match exception {
            Value::Object(object) => object.class().to_owned(),
            _ => String::new(),
        };
        let mut file = match call(exception, "getFile") {
            Value::Null => None,
            other => Some(text(&other).to_string_lossy().into_owned()),
        };
        let mut line = match call(exception, "getLine") {
            Value::Int(number) => Some(number),
            _ => None,
        };
        let trace: Vec<PhpArray> = match call(exception, "getTrace") {
            Value::Array(frames) => frames
                .values()
                .filter_map(|frame| match frame {
                    Value::Array(frame) => Some(frame.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let trace = fetch_trace(&trace, &mut file, &mut line, &IgnoreTraceCalls::Number(0));
        let message = ErrorMessage {
            code: call(exception, "getCode"),
            class,
            data: self.base.dump(&call(exception, "getMessage")),
            file,
            line,
            trace: Some(trace),
        };
        self.send_message(message);
    }

    /// `sendMessage($message)`: unless the message is ignored.
    fn send_message(&self, message: ErrorMessage) {
        if !self.is_ignored(&message) {
            self.base.send_message(Message::Error(message.clone()));
            lock(&self.sent_messages).push(message);
        }
    }

    /// `isIgnored($message)`.
    fn is_ignored(&self, message: &ErrorMessage) -> bool {
        if self.ignore_repeated_source.load(Ordering::Relaxed)
            && message
                .file
                .as_deref()
                .is_some_and(|file| !file.is_empty() && file != "0")
        {
            return lock(&self.sent_messages).iter().any(|sent| {
                sent.file == message.file
                    && sent.line == message.line
                    && sent.class == message.class
            });
        }
        false
    }
}

/// `getErrorTypeByCode($code)`: the name of PHP's error constant, else
/// the code as text.
fn get_error_type_by_code(code: &Value) -> String {
    let key = match code {
        Value::Int(number) => Some(*number),
        Value::String(string) if numeric::is_numeric(string.as_bytes()) => {
            match Key::from(string.clone()) {
                key if key.as_int().is_some() => key.as_int(),
                _ => None,
            }
        }
        _ => None,
    };
    key.and_then(|key| {
        ERRORS_CONSTANTS
            .iter()
            .find(|(value, _)| *value == key)
            .map(|(_, name)| (*name).to_owned())
    })
    .unwrap_or_else(|| text(code).to_string_lossy().into_owned())
}

/// `$exception->$method()`.
fn call(exception: &Value, method: &str) -> Value {
    match exception {
        Value::Object(object) => object
            .call_method(method, &[])
            .and_then(Result::ok)
            .unwrap_or_default(),
        _ => Value::Null,
    }
}
