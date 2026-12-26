//! `Logger`: the channel that sends records to its handlers, after its
//! processors. It implements PSR-3's `LoggerInterface` (php2rs-php-fig-log).
//!
//! A PHP logger is one object that handlers may also hold (a handler that
//! logs while it handles); here its state is behind locks and every
//! method takes `&self`, so a logger can be shared too.
//!
//! Not ported: serialization (`__serialize()`, `__unserialize()`). The
//! infinite-loop guard counts per thread, as PHP counts per fiber.
//!
//! Upstream: monolog/monolog src/Monolog/Logger.php

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};

use php2rs_compatibility_tools::date::{
    DateTimeImmutable, DateTimeZone, date_default_timezone_get,
};
use php2rs_compatibility_tools::value;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_php_fig_log::{Context, ContextValue, LogLevel, LoggerInterface};

use crate::shared::lock;
use crate::throwable::ThrowableObject;
use crate::{
    JsonSerializableDateTimeImmutable, Level, LevelSpec, LogRecord, SharedHandler, SharedProcessor,
};

/// The time a clock gives (`ClockInterface::now()`): any date, or
/// Monolog's own, which the logger then uses as it is.
#[derive(Debug, Clone, PartialEq)]
pub enum ClockNow {
    /// A `DateTimeImmutable`.
    Date(DateTimeImmutable),
    /// A `JsonSerializableDateTimeImmutable`.
    Monolog(JsonSerializableDateTimeImmutable),
}

/// PSR-20's `ClockInterface`: where the logger reads the time of its
/// records.
pub trait ClockInterface: Send + Sync {
    /// `now()`.
    fn now(&self) -> ClockNow;
}

/// A clock, shared as PHP shares the object.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP clock object is a handle: the logger and its caller hold the same one"
)]
pub type SharedClock = Arc<dyn ClockInterface>;

/// The exception handler (`setExceptionHandler()`): it gets what a
/// handler or processor threw, and the record.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP Closure is a handle: getExceptionHandler() gives the same one back"
)]
pub type ExceptionHandler = Arc<dyn Fn(&Thrown, &LogRecord) + Send + Sync>;

/// Monolog's log channel.
pub struct Logger {
    name: String,
    state: Mutex<State>,
    microsecond_timestamps: AtomicBool,
    detect_cycles: AtomicBool,
    log_depth: Mutex<HashMap<ThreadId, u32>>,
}

#[derive(Clone)]
struct State {
    handlers: Vec<SharedHandler>,
    processors: Vec<SharedProcessor>,
    timezone: DateTimeZone,
    clock: Option<SharedClock>,
    exception_handler: Option<ExceptionHandler>,
}

impl fmt::Debug for Logger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = lock(&self.state);
        f.debug_struct("Logger")
            .field("name", &self.name)
            .field("handlers", &state.handlers.len())
            .field("processors", &state.processors.len())
            .field("timezone", &state.timezone.get_name())
            .finish_non_exhaustive()
    }
}

impl Logger {
    /// `Logger::API`: the major version of the Monolog API.
    pub const API: i64 = 3;

    /// `new Logger($name)`: no handlers, no processors, the default
    /// time zone, the system clock.
    pub fn new(name: impl Into<String>) -> Self {
        Self::with(name, Vec::new(), Vec::new(), None, None)
    }

    /// `new Logger($name, $handlers, $processors, $timezone, $clock)`.
    /// The first handler of `handlers` is the first one called.
    pub fn with(
        name: impl Into<String>,
        handlers: Vec<SharedHandler>,
        processors: Vec<SharedProcessor>,
        timezone: Option<DateTimeZone>,
        clock: Option<SharedClock>,
    ) -> Self {
        Self {
            name: name.into(),
            state: Mutex::new(State {
                handlers,
                processors,
                timezone: timezone.unwrap_or_else(date_default_timezone_get),
                clock,
                exception_handler: None,
            }),
            microsecond_timestamps: AtomicBool::new(true),
            detect_cycles: AtomicBool::new(true),
            log_depth: Mutex::new(HashMap::new()),
        }
    }

    /// `getName()`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `withName($name)`: a copy of the logger with another name; the
    /// handlers and processors are the same objects.
    #[must_use]
    pub fn with_name(&self, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            state: Mutex::new(lock(&self.state).clone()),
            microsecond_timestamps: AtomicBool::new(
                self.microsecond_timestamps.load(Ordering::Relaxed),
            ),
            detect_cycles: AtomicBool::new(self.detect_cycles.load(Ordering::Relaxed)),
            log_depth: Mutex::new(HashMap::new()),
        }
    }

    /// `pushHandler($handler)`: the new handler is called first.
    pub fn push_handler(&self, handler: SharedHandler) -> &Self {
        lock(&self.state).handlers.insert(0, handler);
        self
    }

    /// `popHandler()`: removes the first handler. An empty stack is a
    /// `LogicException`.
    pub fn pop_handler(&self) -> Result<SharedHandler, Thrown> {
        let mut state = lock(&self.state);
        if state.handlers.is_empty() {
            return Err(Thrown::new(
                "LogicException",
                "You tried to pop from an empty handler stack.",
                0,
            ));
        }
        Ok(state.handlers.remove(0))
    }

    /// `setHandlers($handlers)`: replaces the stack; the first handler of
    /// `handlers` is called first.
    pub fn set_handlers(&self, handlers: Vec<SharedHandler>) -> &Self {
        lock(&self.state).handlers = handlers;
        self
    }

    /// `getHandlers()`.
    pub fn get_handlers(&self) -> Vec<SharedHandler> {
        lock(&self.state).handlers.clone()
    }

    /// `pushProcessor($callback)`: the new processor runs first.
    pub fn push_processor(&self, processor: SharedProcessor) -> &Self {
        lock(&self.state).processors.insert(0, processor);
        self
    }

    /// `popProcessor()`: an empty stack is a `LogicException`.
    pub fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        let mut state = lock(&self.state);
        if state.processors.is_empty() {
            return Err(Thrown::new(
                "LogicException",
                "You tried to pop from an empty processor stack.",
                0,
            ));
        }
        Ok(state.processors.remove(0))
    }

    /// `getProcessors()`.
    pub fn get_processors(&self) -> Vec<SharedProcessor> {
        lock(&self.state).processors.clone()
    }

    /// `useMicrosecondTimestamps($micro)`: whether record dates show
    /// microseconds when serialized.
    pub fn use_microsecond_timestamps(&self, micro: bool) -> &Self {
        self.microsecond_timestamps.store(micro, Ordering::Relaxed);
        self
    }

    /// `useLoggingLoopDetection($detectCycles)`.
    pub fn use_logging_loop_detection(&self, detect_cycles: bool) -> &Self {
        self.detect_cycles.store(detect_cycles, Ordering::Relaxed);
        self
    }

    /// `addRecord($level, $message, $context, $datetime)`: true when a
    /// handler handled the record. An integer level of 0 to 7 is an
    /// RFC 5424 severity. What a handler or processor throws goes to the
    /// exception handler, or out of this method when there is none.
    pub fn add_record(
        &self,
        level: impl Into<LevelSpec>,
        message: &str,
        context: PhpArray,
        datetime: Option<JsonSerializableDateTimeImmutable>,
    ) -> Result<bool, Thrown> {
        let level = match level.into() {
            LevelSpec::Int(value) => {
                Level::from_rfc5424(value).map_or(LevelSpec::Int(value), LevelSpec::Level)
            }
            other => other,
        };
        let detect_cycles = self.detect_cycles.load(Ordering::Relaxed);
        let depth = if detect_cycles { self.enter() } else { 0 };
        let result = self.add_record_at_depth(depth, &level, message, context, datetime);
        if detect_cycles {
            self.leave();
        }
        result
    }

    fn add_record_at_depth(
        &self,
        depth: u32,
        level: &LevelSpec,
        message: &str,
        context: PhpArray,
        datetime: Option<JsonSerializableDateTimeImmutable>,
    ) -> Result<bool, Thrown> {
        if depth == 3 {
            self.warning(
                "A possible infinite logging loop was detected and aborted. It appears some of your handler code is triggering logging, see the previous log record for a hint as to what may be the cause.",
                Context::new(),
            );
            return Ok(false);
        } else if depth >= 5 {
            // Depth 4 is let through, so the warning above can be logged.
            return Ok(false);
        }
        let state = lock(&self.state).clone();
        let mut record_initialized = state.processors.is_empty();
        let mut record = LogRecord::new(
            datetime.unwrap_or_else(|| self.create_date_time(&state)),
            self.name.clone(),
            level.to_level()?,
            message,
            context,
        );
        let mut handled = false;
        for handler in &state.handlers {
            if !record_initialized {
                if !handler.is_handling(&record) {
                    continue;
                }
                for processor in &state.processors {
                    match processor.process(record.clone()) {
                        Ok(processed) => record = processed,
                        Err(thrown) => {
                            return self.handle_exception(&state, thrown, &record);
                        }
                    }
                }
                record_initialized = true;
            }
            handled = true;
            match handler.handle(record.clone()) {
                Ok(true) => break,
                Ok(false) => {}
                Err(thrown) => return self.handle_exception(&state, thrown, &record),
            }
        }
        Ok(handled)
    }

    /// One more record being logged on this thread: the new depth.
    fn enter(&self) -> u32 {
        let mut depths = lock(&self.log_depth);
        let depth = depths.entry(thread::current().id()).or_insert(0);
        *depth += 1;
        let depth = *depth;
        drop(depths);
        depth
    }

    fn leave(&self) {
        let mut depths = lock(&self.log_depth);
        let id = thread::current().id();
        if let Some(depth) = depths.get_mut(&id) {
            *depth = depth.saturating_sub(1);
            if *depth == 0 {
                depths.remove(&id);
            }
        }
    }

    /// `close()`: closes every handler.
    pub fn close(&self) -> Result<(), Thrown> {
        for handler in self.get_handlers() {
            handler.close()?;
        }
        Ok(())
    }

    /// `reset()`: resets every handler and processor, as between two
    /// requests of a long-running process.
    pub fn reset(&self) {
        let state = lock(&self.state).clone();
        for handler in &state.handlers {
            handler.reset();
        }
        for processor in &state.processors {
            processor.reset();
        }
    }

    /// `Logger::getLevelName($level)`.
    pub fn get_level_name(level: impl Into<LevelSpec>) -> Result<&'static str, Thrown> {
        Ok(level.into().to_level()?.get_name())
    }

    /// `Logger::toMonologLevel($level)`.
    pub fn to_monolog_level(level: impl Into<LevelSpec>) -> Result<Level, Thrown> {
        level.into().to_level()
    }

    /// `isHandling($level)`: whether a handler takes records of `level`.
    pub fn is_handling(&self, level: impl Into<LevelSpec>) -> Result<bool, Thrown> {
        let level = level.into().to_level()?;
        let state = lock(&self.state).clone();
        let record = LogRecord::new(
            self.create_date_time(&state),
            self.name.clone(),
            level,
            "",
            PhpArray::new(),
        );
        Ok(state
            .handlers
            .iter()
            .any(|handler| handler.is_handling(&record)))
    }

    /// `setExceptionHandler($callback)`.
    pub fn set_exception_handler(&self, callback: Option<ExceptionHandler>) -> &Self {
        lock(&self.state).exception_handler = callback;
        self
    }

    /// `getExceptionHandler()`.
    pub fn get_exception_handler(&self) -> Option<ExceptionHandler> {
        lock(&self.state).exception_handler.clone()
    }

    /// `log($level, $message, $context)`: an integer level of 0 to 7 is
    /// an RFC 5424 severity. Errors go out as `addRecord()`'s do.
    pub fn log_record(
        &self,
        level: impl Into<LevelSpec>,
        message: &str,
        context: PhpArray,
    ) -> Result<(), Thrown> {
        let level = match level.into() {
            LevelSpec::Int(value) => {
                Level::from_rfc5424(value).map_or(LevelSpec::Int(value), LevelSpec::Level)
            }
            LevelSpec::Name(name) => match name.parse::<i64>().ok().and_then(Level::from_rfc5424) {
                // isset(self::RFC_5424_LEVELS[$level]) also takes "7".
                Some(level) if name.bytes().all(|b| b.is_ascii_digit()) => LevelSpec::Level(level),
                Some(_) | None => LevelSpec::Name(name),
            },
            level @ LevelSpec::Level(_) => level,
        };
        let level = level.to_level()?;
        self.add_record(level, message, context, None).map(|_| ())
    }

    /// `setTimezone($tz)`.
    pub fn set_timezone(&self, timezone: DateTimeZone) -> &Self {
        lock(&self.state).timezone = timezone;
        self
    }

    /// `getTimezone()`.
    pub fn get_timezone(&self) -> DateTimeZone {
        lock(&self.state).timezone.clone()
    }

    /// `setClock($clock)`.
    pub fn set_clock(&self, clock: Option<SharedClock>) -> &Self {
        lock(&self.state).clock = clock;
        self
    }

    /// `getClock()`.
    pub fn get_clock(&self) -> Option<SharedClock> {
        lock(&self.state).clock.clone()
    }

    /// `createDateTime()`: now, from the clock if there is one, in the
    /// logger's time zone.
    fn create_date_time(&self, state: &State) -> JsonSerializableDateTimeImmutable {
        let micro = self.microsecond_timestamps.load(Ordering::Relaxed);
        let Some(clock) = &state.clock else {
            return JsonSerializableDateTimeImmutable::new(micro, Some(&state.timezone));
        };
        match clock.now() {
            ClockNow::Monolog(now) => now,
            ClockNow::Date(now) => JsonSerializableDateTimeImmutable::from_date(
                micro,
                DateTimeImmutable::from_parts(
                    now.get_timestamp(),
                    now.get_microsecond(),
                    state.timezone.clone(),
                ),
            ),
        }
    }

    /// `handleException($e, $record)`: the exception handler gets it, or
    /// it goes on.
    #[expect(
        clippy::unused_self,
        reason = "PHP's protected method, kept for subclasses"
    )]
    fn handle_exception(
        &self,
        state: &State,
        thrown: Thrown,
        record: &LogRecord,
    ) -> Result<bool, Thrown> {
        match &state.exception_handler {
            None => Err(thrown),
            Some(handler) => {
                handler(&thrown, record);
                Ok(true)
            }
        }
    }
}

/// A PSR-3 context as a PHP array; an `exception` entry becomes a PHP
/// exception object ([`ThrowableObject`]).
pub fn context_array(context: Context) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in context {
        let value = match value {
            ContextValue::String(string) => Value::from(string),
            ContextValue::Exception(error) => ThrowableObject::from_error(&*error).object(),
            ContextValue::Value(value) => value,
        };
        array.insert(value::Key::from_bytes(key.as_bytes()), value);
    }
    array
}

/// PSR-3: Monolog's `log()` and level methods. PSR-3 methods return
/// nothing, so what a handler throws without an exception handler is
/// dropped here; call [`Logger::add_record`] to get it.
impl LoggerInterface for Logger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        let _ = self.add_record(Level::from(level), message, context_array(context), None);
    }
}
