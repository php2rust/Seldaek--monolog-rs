//! `IntrospectionProcessor`: adds the file, line, class and function of
//! the call that logged the record to `extra`.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/IntrospectionProcessor.php
//!
//! PHP reads its own call stack. The port reads the Rust call stack with
//! [`php_error::debug_backtrace`]: a method's class is its type
//! (`acme::Tester` for `<acme::Tester>::test`), and a function outside of a
//! type has no class and its whole path as its name (`acme::tester`). The
//! partials that mark library frames are Rust paths, so `Monolog\` is
//! `php2rs_seldaek_monolog::`, and they also skip functions whose path holds them, as Rust
//! library code is in functions as well as in types. Rust has no
//! `call_user_func`: the frames of `core`, `alloc` and `std` take its place
//! in `SKIP_FUNCTIONS`.
//!
//! Class and function names need full debug information (`debug = "full"`):
//! with line tables only, some frames have a name without its path.

use php2rs_compatibility_tools::value::{Thrown, Value};

use super::ProcessorInterface;
use crate::php_error::debug_backtrace;
use crate::throwable::Frame;
use crate::{Level, LevelSpec, LogRecord};

/// `SKIP_CLASSES`: the frames of this library.
const SKIP_CLASSES: [&str; 1] = [concat!(env!("CARGO_CRATE_NAME"), "::")];

/// `SKIP_FUNCTIONS`: the Rust paths that stand for `call_user_func` and
/// `call_user_func_array`.
const SKIP_FUNCTIONS: [&str; 3] = ["core::", "alloc::", "std::"];

/// `new IntrospectionProcessor($level, $skipClassesPartials,
/// $skipStackFramesCount)`: adds the file, line, class and function of the call
/// that logged the record to `extra`.
#[derive(Debug, Clone)]
pub struct IntrospectionProcessor {
    level: Level,
    skip_classes_partials: Vec<String>,
    skip_stack_frames_count: usize,
}

impl IntrospectionProcessor {
    /// `new IntrospectionProcessor($level, $skipClassesPartials,
    /// $skipStackFramesCount)`; `Psr\Log\InvalidArgumentException` for an
    /// unknown level.
    pub fn new(
        level: impl Into<LevelSpec>,
        skip_classes_partials: Vec<String>,
        skip_stack_frames_count: usize,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            level: level.into().to_level()?,
            skip_classes_partials: SKIP_CLASSES
                .iter()
                .map(|&part| part.to_owned())
                .chain(skip_classes_partials)
                .collect(),
            skip_stack_frames_count,
        })
    }

    /// Whether the loop of `__invoke()` skips a frame: a frame of a class
    /// that holds one of the partials, or one of `SKIP_FUNCTIONS`. Rust
    /// puts library code in functions as well as in types, so a function
    /// whose path holds one of the partials is skipped too.
    fn is_skipped(&self, frame: &Frame) -> bool {
        let path = frame_path(frame);
        self.skip_classes_partials
            .iter()
            .any(|part| path.contains(part.as_str()))
            || SKIP_FUNCTIONS.iter().any(|prefix| path.starts_with(prefix))
    }
}

impl Default for IntrospectionProcessor {
    fn default() -> Self {
        Self {
            level: Level::Debug,
            skip_classes_partials: SKIP_CLASSES.iter().map(|&part| part.to_owned()).collect(),
            skip_stack_frames_count: 0,
        }
    }
}

/// The path of a frame: `class::function`, or the function's path.
fn frame_path(frame: &Frame) -> String {
    frame.class.as_ref().map_or_else(
        || frame.function.clone(),
        |class| format!("{class}::{}", frame.function),
    )
}

/// `$value ?? null`.
fn or_null<T: Into<Value>>(value: Option<T>) -> Value {
    value.map_or(Value::Null, Into::into)
}

impl ProcessorInterface for IntrospectionProcessor {
    fn process(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        // return if the level is not high enough
        if record.level.is_lower_than(self.level) {
            return Ok(record);
        }

        let trace = debug_backtrace();
        // skip first since it's always the current method, and the
        // call_user_func call is also skipped
        let trace = trace.get(2..).unwrap_or_default();

        let mut i = 0;
        while trace.get(i).is_some_and(|frame| self.is_skipped(frame)) {
            i += 1;
        }

        i += self.skip_stack_frames_count;

        // we should have the call source now
        let caller = i.checked_sub(1).and_then(|previous| trace.get(previous));
        let frame = trace.get(i);
        let extra = &mut record.extra;
        extra.insert(
            "file",
            or_null(caller.and_then(|frame| frame.file.as_deref())),
        );
        extra.insert("line", or_null(caller.and_then(|frame| frame.line)));
        extra.insert(
            "class",
            or_null(frame.and_then(|frame| frame.class.as_deref())),
        );
        extra.insert(
            "callType",
            or_null(frame.and_then(|frame| frame.call_type.as_deref())),
        );
        extra.insert(
            "function",
            or_null(frame.map(|frame| frame.function.as_str())),
        );
        Ok(record)
    }
}
