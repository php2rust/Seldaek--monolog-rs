//! `ErrorHandler`: logs PHP errors, uncaught exceptions and fatal errors
//! through a logger.
//!
//! Rust equivalents stand for PHP's hooks:
//!
//! - Errors come from [`crate::php_error`]: `registerErrorHandler()`
//!   installs the handler with its `set_error_handler()`, and errors are
//!   raised with its `trigger_error()`. Stack traces are its
//!   `debug_backtrace()`, which reads the Rust call stack.
//! - Uncaught exceptions are panics: `registerExceptionHandler()` sets a
//!   panic hook (`std::panic::set_hook`), and the previous hook is the
//!   previous handler. A panic with a [`Thrown`] or [`ThrowableObject`]
//!   payload keeps its class; any other panic is an `Error` with the panic
//!   message, at the panic's file and line. Rust calls a hook for every
//!   panic, also one a caller catches, and the panic goes on after the
//!   hook: the handler does not `exit(255)`, and with no web request it
//!   sets no HTTP status.
//! - Rust has no shutdown functions: `registerFatalHandler()` prepares the
//!   handler, and the program calls [`ErrorHandler::handle_fatal_error`]
//!   when it ends. A fatal error is an `E_USER_ERROR` raised while the
//!   fatal handler is registered, or the last error the standard handler
//!   took.
//!
//! Upstream: monolog/monolog src/Monolog/ErrorHandler.php

#![expect(
    clippy::disallowed_types,
    reason = "the handler is shared by its caller, the error handler stack and the panic hook, as PHP shares the object"
)]

use std::collections::BTreeMap;
use std::fmt;
use std::panic::{self, PanicHookInfo};
use std::sync::{Arc, Mutex, MutexGuard};

use php2rs_compatibility_tools::value;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_php_fig_log::{ContextValue, LogLevel, LoggerInterface};

use crate::SharedMonologLogger;
use crate::handler::SharedLogger;
use crate::php_error::{
    self, E_COMPILE_ERROR, E_COMPILE_WARNING, E_CORE_ERROR, E_CORE_WARNING, E_DEPRECATED, E_ERROR,
    E_NOTICE, E_PARSE, E_RECOVERABLE_ERROR, E_STRICT, E_USER_DEPRECATED, E_USER_ERROR,
    E_USER_NOTICE, E_USER_WARNING, E_WARNING, ErrorHandlerFn,
};
use crate::shared::lock;
use crate::throwable::{Frame, ThrowableObject};
use crate::utils::get_class;

/// `FATAL_ERRORS`.
const FATAL_ERRORS: [i64; 5] = [
    E_ERROR,
    E_PARSE,
    E_CORE_ERROR,
    E_COMPILE_ERROR,
    E_USER_ERROR,
];

/// A panic hook, as `std::panic::take_hook()` gives it.
type PanicHook = Box<dyn Fn(&PanicHookInfo<'_>) + Send + Sync>;

/// The logger: a Monolog logger (whose handlers a fatal error closes) or
/// any PSR-3 logger.
#[derive(Clone)]
pub enum ErrorLogger {
    /// A Monolog `Logger`.
    Monolog(SharedMonologLogger),
    /// Any other `LoggerInterface`.
    Psr(SharedLogger),
}

impl fmt::Debug for ErrorLogger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Monolog(_) => "Monolog",
            Self::Psr(_) => "Psr",
        })
    }
}

impl From<SharedMonologLogger> for ErrorLogger {
    fn from(logger: SharedMonologLogger) -> Self {
        Self::Monolog(logger)
    }
}

impl From<SharedLogger> for ErrorLogger {
    fn from(logger: SharedLogger) -> Self {
        Self::Psr(logger)
    }
}

impl ErrorLogger {
    pub(crate) fn log(&self, level: LogLevel, message: &str, context: Vec<(String, ContextValue)>) {
        match self {
            Self::Monolog(logger) => logger.log(level, message, context),
            Self::Psr(logger) => logger.log(level, message, context),
        }
    }
}

/// `$previousErrorHandler`.
#[derive(Clone)]
pub enum PreviousErrorHandler {
    /// `true`: PHP's standard handler runs after this one.
    Standard,
    /// The handler that was installed before.
    Handler(ErrorHandlerFn),
}

impl fmt::Debug for PreviousErrorHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Standard => "Standard",
            Self::Handler(_) => "Handler",
        })
    }
}

/// The error data a fatal error leaves (`$lastFatalData`).
#[derive(Debug, Clone)]
struct FatalData {
    error_type: i64,
    message: String,
    file: String,
    line: i64,
    trace: Option<Vec<Frame>>,
}

impl FatalData {
    /// The same error, whether or not it has a trace.
    fn is_same_error(&self, other: &Self) -> bool {
        (self.error_type, &self.message, &self.file, self.line)
            == (other.error_type, &other.message, &other.file, other.line)
    }
}

/// The handler's properties.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the flags are the PHP class's boolean properties"
)]
struct State {
    previous_exception_handler: Option<Arc<PanicHook>>,
    uncaught_exception_level_map: Vec<(String, LogLevel)>,
    previous_error_handler: Option<PreviousErrorHandler>,
    error_level_map: BTreeMap<i64, LogLevel>,
    handle_only_reported_errors: bool,
    has_fatal_error_handler: bool,
    capture_stack_trace_types: i64,
    fatal_level: LogLevel,
    reserved_memory: Option<String>,
    last_fatal_data: Option<FatalData>,
}

struct Inner {
    logger: ErrorLogger,
    state: Mutex<State>,
}

/// `ErrorHandler`. Clones share the same handler.
#[derive(Clone)]
pub struct ErrorHandler {
    inner: Arc<Inner>,
}

impl fmt::Debug for ErrorHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ErrorHandler")
            .field("logger", &self.inner.logger)
            .finish_non_exhaustive()
    }
}

impl ErrorHandler {
    /// `new ErrorHandler($logger)`.
    pub fn new(logger: impl Into<ErrorLogger>) -> Self {
        Self {
            inner: Arc::new(Inner {
                logger: logger.into(),
                state: Mutex::new(State {
                    previous_exception_handler: None,
                    uncaught_exception_level_map: Vec::new(),
                    previous_error_handler: None,
                    error_level_map: BTreeMap::new(),
                    handle_only_reported_errors: true,
                    has_fatal_error_handler: false,
                    capture_stack_trace_types: 0,
                    fatal_level: LogLevel::Alert,
                    reserved_memory: None,
                    last_fatal_data: None,
                }),
            }),
        }
    }

    /// `ErrorHandler::register($logger, $errorLevelMap,
    /// $exceptionLevelMap, $fatalLevel)`: `None` is PHP's `false` (that
    /// part is not registered); a fatal level of `Some(None)` is PHP's
    /// `null` (the default level).
    #[expect(
        clippy::option_option,
        reason = "PHP's false (skip), null (default level) and a level"
    )]
    pub fn register(
        logger: impl Into<ErrorLogger>,
        error_level_map: Option<BTreeMap<i64, LogLevel>>,
        exception_level_map: Option<Vec<(String, LogLevel)>>,
        fatal_level: Option<Option<LogLevel>>,
    ) -> Self {
        let handler = Self::new(logger);
        if let Some(level_map) = error_level_map {
            handler.register_error_handler(level_map, true, -1, true);
        }
        if let Some(level_map) = exception_level_map {
            handler.register_exception_handler(level_map, true);
        }
        if let Some(level) = fatal_level {
            handler.register_fatal_handler(level, 20);
        }
        handler
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.inner.state)
    }

    /// `registerExceptionHandler($levelMap, $callPrevious)`: a panic hook.
    pub fn register_exception_handler(
        &self,
        level_map: Vec<(String, LogLevel)>,
        call_previous: bool,
    ) -> &Self {
        let previous = panic::take_hook();
        let inner = Arc::clone(&self.inner);
        panic::set_hook(Box::new(move |info| Inner::handle_exception(&inner, info)));
        let mut state = self.state();
        state.uncaught_exception_level_map = level_map;
        for (class, level) in Self::default_exception_level_map() {
            if !state
                .uncaught_exception_level_map
                .iter()
                .any(|(name, _)| *name == class)
            {
                state.uncaught_exception_level_map.push((class, level));
            }
        }
        if call_previous {
            state.previous_exception_handler = Some(Arc::new(previous));
        }
        drop(state);
        self
    }

    /// `registerErrorHandler($levelMap, $callPrevious, $errorTypes,
    /// $handleOnlyReportedErrors)`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "PHP's registerErrorHandler() signature"
    )]
    pub fn register_error_handler(
        &self,
        level_map: BTreeMap<i64, LogLevel>,
        call_previous: bool,
        error_types: i64,
        handle_only_reported_errors: bool,
    ) -> &Self {
        let this = self.clone();
        let previous = php_error::set_error_handler(
            Some(Arc::new(move |code, message: &str, file: &str, line| {
                this.handle_error(code, message, file, line)
            })),
            error_types,
        );
        let mut state = self.state();
        let mut error_level_map = Self::default_error_level_map();
        error_level_map.extend(level_map);
        state.error_level_map = error_level_map;
        state.previous_error_handler = call_previous.then(|| {
            previous.map_or(
                PreviousErrorHandler::Standard,
                PreviousErrorHandler::Handler,
            )
        });
        state.handle_only_reported_errors = handle_only_reported_errors;
        drop(state);
        self
    }

    /// `registerFatalHandler($level, $reservedMemorySize)`: `None` is
    /// `LogLevel::ALERT`. Rust has no shutdown functions: call
    /// [`Self::handle_fatal_error`] when the program ends.
    pub fn register_fatal_handler(
        &self,
        level: Option<LogLevel>,
        reserved_memory_size: usize,
    ) -> &Self {
        let mut state = self.state();
        state.reserved_memory = Some(" ".repeat(1024 * reserved_memory_size));
        state.fatal_level = level.unwrap_or(LogLevel::Alert);
        state.has_fatal_error_handler = true;
        drop(state);
        self
    }

    /// `captureStackTraces($capture, $errorTypes)`.
    pub fn capture_stack_traces(&self, capture: bool, error_types: i64) -> &Self {
        self.state().capture_stack_trace_types = if capture { error_types } else { 0 };
        self
    }

    /// `defaultExceptionLevelMap()`.
    pub fn default_exception_level_map() -> Vec<(String, LogLevel)> {
        vec![
            ("ParseError".to_owned(), LogLevel::Critical),
            ("Throwable".to_owned(), LogLevel::Error),
        ]
    }

    /// `defaultErrorLevelMap()`.
    pub fn default_error_level_map() -> BTreeMap<i64, LogLevel> {
        BTreeMap::from([
            (E_ERROR, LogLevel::Critical),
            (E_WARNING, LogLevel::Warning),
            (E_PARSE, LogLevel::Alert),
            (E_NOTICE, LogLevel::Notice),
            (E_CORE_ERROR, LogLevel::Critical),
            (E_CORE_WARNING, LogLevel::Warning),
            (E_COMPILE_ERROR, LogLevel::Alert),
            (E_COMPILE_WARNING, LogLevel::Warning),
            (E_USER_ERROR, LogLevel::Error),
            (E_USER_WARNING, LogLevel::Warning),
            (E_USER_NOTICE, LogLevel::Notice),
            (E_STRICT, LogLevel::Notice),
            (E_RECOVERABLE_ERROR, LogLevel::Error),
            (E_DEPRECATED, LogLevel::Notice),
            (E_USER_DEPRECATED, LogLevel::Notice),
        ])
    }

    /// `handleError($code, $message, $file, $line)`: what the error
    /// handler answers, or what the previous handler throws.
    pub fn handle_error(
        &self,
        code: i64,
        message: &str,
        file: &str,
        line: i64,
    ) -> Result<bool, Thrown> {
        let state = self.state();
        if state.handle_only_reported_errors && php_error::error_reporting() & code == 0 {
            return Ok(false);
        }
        let is_fatal = state.has_fatal_error_handler && FATAL_ERRORS.contains(&code);
        let capture = is_fatal || state.capture_stack_trace_types & code != 0;
        let level = state
            .error_level_map
            .get(&code)
            .copied()
            .unwrap_or(LogLevel::Critical);
        drop(state);

        // debug_backtrace() starts at the call that raised the error, so
        // there is no handleError frame to remove.
        let trace = capture.then(php_error::debug_backtrace);

        if is_fatal {
            self.state().last_fatal_data = Some(FatalData {
                error_type: code,
                message: message.to_owned(),
                file: file.to_owned(),
                line,
                trace,
            });
        } else {
            let mut context = error_context(code, message, file, line);
            if let Some(trace) = trace {
                context.push((
                    "exception".to_owned(),
                    ContextValue::Value(create_error_exception(code, message, file, line, trace)),
                ));
            }
            self.inner.logger.log(
                level,
                &format!("{}: {message}", Self::code_to_string(code)),
                context,
            );
        }

        let previous = self.state().previous_error_handler.clone();
        match previous {
            Some(PreviousErrorHandler::Standard) => Ok(false),
            Some(PreviousErrorHandler::Handler(handler)) => handler(code, message, file, line),
            None => Ok(true),
        }
    }

    /// `handleFatalError()`: logs the last fatal errors, then closes the
    /// handlers of a Monolog logger.
    pub fn handle_fatal_error(&self) {
        let (last_fatal_data, fatal_level) = {
            let mut state = self.state();
            state.reserved_memory = Some(String::new());
            (state.last_fatal_data.clone(), state.fatal_level)
        };
        // An E_USER_ERROR which got handled does not stop the program, so
        // it can be followed by another fatal error. That one is logged
        // first.
        let last_error = php_error::error_get_last()
            .map(|error| FatalData {
                error_type: error.error_type,
                message: error.message,
                file: error.file,
                line: error.line,
                trace: None,
            })
            .filter(|error| {
                FATAL_ERRORS.contains(&error.error_type)
                    && last_fatal_data
                        .as_ref()
                        .is_none_or(|data| !data.is_same_error(error))
            });
        let errors: Vec<FatalData> = last_error.into_iter().chain(last_fatal_data).collect();
        if errors.is_empty() {
            return;
        }
        for error in errors {
            self.log_fatal_error(fatal_level, error);
        }
        if let ErrorLogger::Monolog(logger) = &self.inner.logger {
            for handler in logger.get_handlers() {
                let _ = handler.close();
            }
        }
    }

    fn log_fatal_error(&self, fatal_level: LogLevel, error: FatalData) {
        let mut context = error_context(error.error_type, &error.message, &error.file, error.line);
        context.push((
            "trace".to_owned(),
            ContextValue::Value(
                error
                    .trace
                    .as_ref()
                    .map_or(Value::Null, |trace| trace_value(trace)),
            ),
        ));
        if let Some(trace) = error.trace {
            context.push((
                "exception".to_owned(),
                ContextValue::Value(create_error_exception(
                    error.error_type,
                    &error.message,
                    &error.file,
                    error.line,
                    trace,
                )),
            ));
        }
        self.inner.logger.log(
            fatal_level,
            &format!(
                "Fatal Error ({}): {}",
                Self::code_to_string(error.error_type),
                error.message
            ),
            context,
        );
    }

    /// `codeToString($code)`.
    pub const fn code_to_string(code: i64) -> &'static str {
        match code {
            E_ERROR => "E_ERROR",
            E_WARNING => "E_WARNING",
            E_PARSE => "E_PARSE",
            E_NOTICE => "E_NOTICE",
            E_CORE_ERROR => "E_CORE_ERROR",
            E_CORE_WARNING => "E_CORE_WARNING",
            E_COMPILE_ERROR => "E_COMPILE_ERROR",
            E_COMPILE_WARNING => "E_COMPILE_WARNING",
            E_USER_ERROR => "E_USER_ERROR",
            E_USER_WARNING => "E_USER_WARNING",
            E_USER_NOTICE => "E_USER_NOTICE",
            E_STRICT => "E_STRICT",
            E_RECOVERABLE_ERROR => "E_RECOVERABLE_ERROR",
            E_DEPRECATED => "E_DEPRECATED",
            E_USER_DEPRECATED => "E_USER_DEPRECATED",
            _ => "Unknown PHP error",
        }
    }

    /// `$uncaughtExceptionLevelMap`.
    pub fn uncaught_exception_level_map(&self) -> Vec<(String, LogLevel)> {
        self.state().uncaught_exception_level_map.clone()
    }

    /// Whether `$previousExceptionHandler` is set.
    pub fn has_previous_exception_handler(&self) -> bool {
        self.state().previous_exception_handler.is_some()
    }

    /// `$previousErrorHandler`.
    pub fn previous_error_handler(&self) -> Option<PreviousErrorHandler> {
        self.state().previous_error_handler.clone()
    }

    /// `$hasFatalErrorHandler`.
    pub fn has_fatal_error_handler(&self) -> bool {
        self.state().has_fatal_error_handler
    }

    /// `$reservedMemory`.
    pub fn reserved_memory(&self) -> Option<String> {
        self.state().reserved_memory.clone()
    }

    /// `$fatalLevel`.
    pub fn fatal_level(&self) -> LogLevel {
        self.state().fatal_level
    }
}

impl Inner {
    /// `handleException($e)`, from the panic hook.
    fn handle_exception(inner: &Arc<Self>, info: &PanicHookInfo<'_>) {
        let exception = panic_exception(info);
        let (level, previous) = {
            let state = lock(&inner.state);
            let level = state
                .uncaught_exception_level_map
                .iter()
                .find(|(class, _)| value::PhpObject::instance_of(&exception, class))
                .map_or(LogLevel::Error, |(_, level)| *level);
            (level, state.previous_exception_handler.clone())
        };
        let message = format!(
            "Uncaught Exception {}: \"{}\" at {} line {}",
            get_class(&exception),
            exception.message(),
            exception.file(),
            exception.line()
        );
        inner.logger.log(
            level,
            &message,
            vec![(
                "exception".to_owned(),
                ContextValue::Value(exception.object()),
            )],
        );
        if let Some(previous) = previous {
            previous(info);
        }
    }
}

/// The exception of a panic: a [`ThrowableObject`] or [`Thrown`] payload
/// as it is, any other panic as an `Error` with its message, at the
/// panic's file and line.
fn panic_exception(info: &PanicHookInfo<'_>) -> ThrowableObject {
    let payload = info.payload();
    if let Some(object) = payload.downcast_ref::<ThrowableObject>() {
        return object.clone();
    }
    let thrown = payload
        .downcast_ref::<Thrown>()
        .cloned()
        .unwrap_or_else(|| {
            let message = payload
                .downcast_ref::<&str>()
                .map(|message| (*message).to_owned())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            Thrown::new("Error", message, 0)
        });
    let object = ThrowableObject::new(thrown);
    let Some(location) = info.location() else {
        return object;
    };
    object.at(location.file(), i64::from(location.line()))
}

/// `['code' => ..., 'message' => ..., 'file' => ..., 'line' => ...]`.
fn error_context(code: i64, message: &str, file: &str, line: i64) -> Vec<(String, ContextValue)> {
    vec![
        ("code".to_owned(), ContextValue::Value(Value::Int(code))),
        ("message".to_owned(), ContextValue::Value(message.into())),
        ("file".to_owned(), ContextValue::Value(file.into())),
        ("line".to_owned(), ContextValue::Value(Value::Int(line))),
    ]
}

/// A trace as PHP's array of frames.
fn trace_value(trace: &[Frame]) -> Value {
    Value::Array(PhpArray::list(
        trace.iter().map(|frame| Value::Array(frame.to_array())),
    ))
}

/// `createErrorException($code, $message, $file, $line, $trace)`.
fn create_error_exception(
    code: i64,
    message: &str,
    file: &str,
    line: i64,
    trace: Vec<Frame>,
) -> Value {
    ThrowableObject::new(Thrown::new("ErrorException", message, 0))
        .with_severity(code)
        .at(file, line)
        .with_trace(trace)
        .object()
}
