//! PHP's error functions, which `ErrorHandler` hooks into:
//! `set_error_handler()`, `restore_error_handler()`, `trigger_error()`,
//! `error_reporting()`, `error_get_last()` and `debug_backtrace()`.
//!
//! Rust has no PHP errors. Code raises one with [`trigger_error`], which
//! takes its file and line from the caller (`#[track_caller]`), and an
//! error handler receives it as PHP's would. The handlers and settings are
//! those of the `error_handler` module of `php2rs-compatibility-tools`,
//! which all the ports use: a handler set here gets the errors of the other
//! ports too, and the errors raised here reach a handler set there. An
//! error of another port has no file and line of its own; a handler set
//! here gets the innermost position in the Rust call stack that is not in
//! `php2rs-compatibility-tools`. Each thread has its own handlers and
//! settings, as PHP has one request per process. With no
//! handler, or when the handler answers `false`, PHP's standard handler
//! runs: here it only records the error for [`error_get_last`], as no
//! output is written and nothing stops the program. While a handler runs,
//! errors it raises do not reach it again (PHP does the same).
//!
//! [`debug_backtrace`] reads the Rust call stack with the `backtrace`
//! crate (the one the standard library uses). A Rust frame has a path
//! (`crate::module::function`) where PHP has a class and a function: the
//! path before the last `::` is the frame's `class`. The debug
//! information decides what a frame shows: a call the compiler inlined,
//! or any call in a build with line tables only (this workspace's dev and
//! test profiles), has its function's name without the path, so no class;
//! without debug information there are no file names or lines. As in PHP,
//! each frame's `file` and `line` are where the function was called.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a handler is shared by the handler stack and its previous-handler holders, as PHP shares closures"
)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::Location;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_compatibility_tools::value::error_handler::{
    self, Error, ErrorLevel, Handler as ErrorsHandler, TriggerError,
};

use crate::throwable::Frame;

/// `E_ERROR`.
pub const E_ERROR: i64 = 1;
/// `E_WARNING`.
pub const E_WARNING: i64 = 2;
/// `E_PARSE`.
pub const E_PARSE: i64 = 4;
/// `E_NOTICE`.
pub const E_NOTICE: i64 = 8;
/// `E_CORE_ERROR`.
pub const E_CORE_ERROR: i64 = 16;
/// `E_CORE_WARNING`.
pub const E_CORE_WARNING: i64 = 32;
/// `E_COMPILE_ERROR`.
pub const E_COMPILE_ERROR: i64 = 64;
/// `E_COMPILE_WARNING`.
pub const E_COMPILE_WARNING: i64 = 128;
/// `E_USER_ERROR`.
pub const E_USER_ERROR: i64 = 256;
/// `E_USER_WARNING`.
pub const E_USER_WARNING: i64 = 512;
/// `E_USER_NOTICE`.
pub const E_USER_NOTICE: i64 = 1024;
/// `E_STRICT` (removed in PHP 8.4; its value stays reserved).
pub const E_STRICT: i64 = 2048;
/// `E_RECOVERABLE_ERROR`.
pub const E_RECOVERABLE_ERROR: i64 = 4096;
/// `E_DEPRECATED`.
pub const E_DEPRECATED: i64 = 8192;
/// `E_USER_DEPRECATED`.
pub const E_USER_DEPRECATED: i64 = 16384;
/// `E_ALL`.
pub const E_ALL: i64 = 30719;

/// An error handler: `fn(int $errno, string $errstr, string $errfile,
/// int $errline): bool`. The error is what the handler throws.
pub type ErrorHandlerFn = Arc<dyn Fn(i64, &str, &str, i64) -> Result<bool, Thrown> + Send + Sync>;

/// `error_get_last()`: the last error the standard handler took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastError {
    /// `type`.
    pub error_type: i64,
    /// `message`.
    pub message: String,
    /// `file`.
    pub file: String,
    /// `line`.
    pub line: i64,
}

/// A handler that [`set_error_handler`] installed: as the shared stack
/// has it, and as it was given.
type Installed = (ErrorsHandler, ErrorHandlerFn);

thread_local! {
    /// The handlers set here, last on top; `None` is "no handler".
    static HANDLERS: RefCell<Vec<Option<Installed>>> = const { RefCell::new(Vec::new()) };
    /// Handlers of other ports that a [`ErrorHandlerFn`] stands for, by the
    /// number of their [`Slot`].
    static OTHERS: RefCell<BTreeMap<u64, ErrorsHandler>> = const { RefCell::new(BTreeMap::new()) };
    /// The file and line of the error that [`trigger_error`] raises.
    static LOCATION: RefCell<Option<(String, i64)>> = const { RefCell::new(None) };
    /// The last error with its file and line, and what the shared
    /// `error_get_last()` was at that time: a later error of another port
    /// changes the latter.
    static LAST: RefCell<Option<(LastError, Option<Error>)>> = const { RefCell::new(None) };
}

/// The key of a handler in [`OTHERS`], which leaves the map with the
/// closure that holds the key.
struct Slot(u64);

impl Slot {
    fn new(handler: ErrorsHandler) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        OTHERS.with_borrow_mut(|others| others.insert(id, handler));
        Self(id)
    }

    /// The handler, unless this is another thread.
    fn handler(&self) -> Option<ErrorsHandler> {
        OTHERS.with_borrow(|others| others.get(&self.0).cloned())
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        // The map can be gone when the thread ends. Dropped after the
        // borrow: a handler may own anything.
        let handler = OTHERS.try_with(|others| others.borrow_mut().remove(&self.0));
        drop(handler);
    }
}

/// `set_error_handler($callback, $error_levels)`: the previous handler,
/// or `None` when there was none. A previous handler of another port
/// answers only on this thread.
pub fn set_error_handler(
    handler: Option<ErrorHandlerFn>,
    error_levels: i64,
) -> Option<ErrorHandlerFn> {
    let installed = handler.map(|handler| {
        let callback = handler.clone();
        let shared = ErrorsHandler::new(move |error| {
            // An error that the handler itself raises has another location;
            // an E_USER_ERROR is two errors with the same one.
            let location = LOCATION.take();
            let (file, line) = location.clone().unwrap_or_else(raise_location);
            let answer = callback(
                error.level.constant(),
                &error.message.to_string_lossy(),
                &file,
                line,
            );
            LOCATION.set(location);
            if matches!(answer, Ok(false)) {
                // It is the next error_get_last(), with this location.
                LAST.set(Some((last_error(error, &file, line), Some(error.clone()))));
            }
            answer
        });
        (shared, handler)
    });
    let previous = error_handler::set_error_handler(
        installed.as_ref().map(|(shared, _)| shared.clone()),
        error_levels,
    );
    let previous = previous.map(|previous| {
        let known = HANDLERS.with_borrow(|handlers| {
            handlers
                .iter()
                .rev()
                .flatten()
                .find(|(shared, _)| shared.same(&previous))
                .map(|(_, handler)| handler.clone())
        });
        known.unwrap_or_else(|| other_handler(previous))
    });
    HANDLERS.with_borrow_mut(|handlers| handlers.push(installed));
    previous
}

/// A handler of another port as an [`ErrorHandlerFn`].
fn other_handler(handler: ErrorsHandler) -> ErrorHandlerFn {
    let slot = Slot::new(handler);
    Arc::new(move |code, message: &str, _: &str, _| {
        // Through a method, so that the closure owns the slot.
        match (slot.handler(), error_level(code)) {
            (Some(handler), Some(level)) => handler.call(&Error {
                level,
                message: message.into(),
            }),
            _ => Ok(false),
        }
    })
}

/// The levels an error handler can get.
const fn error_level(code: i64) -> Option<ErrorLevel> {
    Some(match code {
        E_WARNING => ErrorLevel::Warning,
        E_NOTICE => ErrorLevel::Notice,
        E_DEPRECATED => ErrorLevel::Deprecated,
        E_USER_ERROR => ErrorLevel::UserError,
        E_USER_WARNING => ErrorLevel::UserWarning,
        E_USER_NOTICE => ErrorLevel::UserNotice,
        E_USER_DEPRECATED => ErrorLevel::UserDeprecated,
        _ => return None,
    })
}

/// `restore_error_handler()`: the handler before the last one is back.
pub fn restore_error_handler() -> bool {
    error_handler::restore_error_handler();
    // Dropped after the borrow: a handler may own anything.
    drop(HANDLERS.with_borrow_mut(Vec::pop));
    true
}

/// `error_reporting()`.
pub fn error_reporting() -> i64 {
    error_handler::error_reporting()
}

/// `error_reporting($error_level)`: the old level.
pub fn set_error_reporting(error_level: i64) -> i64 {
    error_handler::set_error_reporting(error_level)
}

/// `error_get_last()`. An error of another port has a file and line only
/// when a handler set here got it.
pub fn error_get_last() -> Option<LastError> {
    let shared = error_handler::error_get_last();
    if let Some((last, then)) = LAST.with_borrow(Clone::clone)
        && then == shared
    {
        return Some(last);
    }
    shared.map(|error| last_error(&error, "", 0))
}

/// `error_clear_last()`.
pub fn error_clear_last() {
    error_handler::error_clear_last();
    LAST.set(None);
}

fn last_error(error: &Error, file: &str, line: i64) -> LastError {
    LastError {
        error_type: error.level.constant(),
        message: error.message.to_string_lossy().into_owned(),
        file: file.to_owned(),
        line,
    }
}

/// `trigger_error($message, $error_level)`: raises a user error at the
/// caller's file and line.
///
/// A level other than the four `E_USER_*` is PHP's `ValueError`. As in
/// PHP 8.4, `E_USER_ERROR` first raises an `E_DEPRECATED` error.
///
/// An `E_USER_ERROR` that no handler handles ends a PHP script. Here
/// nothing stops the program: [`error_get_last`] shows the error.
#[track_caller]
#[inline(never)]
pub fn trigger_error(message: &str, error_level: i64) -> Result<bool, Thrown> {
    let location = Location::caller();
    let (file, line) = (location.file(), i64::from(location.line()));
    let before = error_handler::error_get_last();
    let outer = LOCATION.replace(Some((file.to_owned(), line)));
    let result = error_handler::trigger_error(message, error_level);
    LOCATION.set(outer);
    let after = error_handler::error_get_last();
    if let Some(error) = &after
        && (after != before
            || (error.level.constant() == error_level
                && error.message.as_bytes() == message.as_bytes()))
    {
        LAST.set(Some((last_error(error, file, line), after)));
    }
    match result {
        Ok(()) | Err(TriggerError::ScriptEnd(_)) => Ok(true),
        Err(TriggerError::Thrown(thrown)) => Err(thrown),
    }
}

/// A fatal error of the engine, such as an `E_COMPILE_ERROR`: no error
/// handler gets it, only `error_get_last()` in a shutdown function shows
/// it. The program itself stops, or not, as its code says.
#[track_caller]
pub fn fatal_error(error_level: i64, message: &str) {
    let location = Location::caller();
    let last = LastError {
        error_type: error_level,
        message: message.to_owned(),
        file: location.file().to_owned(),
        line: i64::from(location.line()),
    };
    LAST.set(Some((last, error_handler::error_get_last())));
}

/// Where an error of another port was raised: the innermost position that
/// is not in `php2rs-compatibility-tools`, as PHP gives the position of the
/// code that called an internal function. The file decides as well as the
/// path, as the frame of an inlined call can have a name without a path.
fn raise_location() -> (String, i64) {
    let is_internal_file = |file: &str| {
        ["php2rs-compatibility-tools", "backtrace-", "rustc"]
            .iter()
            .any(|part| file.contains(part))
            || file.ends_with(file!())
    };
    rust_frames()
        .into_iter()
        .find(|(path, file, _)| {
            !is_internal(path) && !file.as_deref().is_some_and(is_internal_file)
        })
        .map_or_else(
            || (String::new(), 0),
            |(_, file, line)| (file.unwrap_or_default(), line.unwrap_or_default()),
        )
}

/// The path of a Rust frame: `crate::module::function`, without the hash
/// and with PHP's `{closure}`.
fn frame_path(symbol: &backtrace::BacktraceSymbol) -> Option<String> {
    symbol.name().map(|name| {
        let name = format!("{name:#}");
        // `{closure#0}` is PHP's `{closure}`.
        let mut path = String::with_capacity(name.len());
        let mut rest = name.as_str();
        while let Some(start) = rest.find("{closure#") {
            path.push_str(&rest[..start]);
            path.push_str("{closure}");
            rest = &rest[start..];
            rest = rest.find('}').map_or("", |end| &rest[end + 1..]);
        }
        path.push_str(rest);
        path
    })
}

/// Whether a frame is `trigger_error()`: a frame of an inlined call or
/// built with line tables only has the function's name without its path.
fn is_trigger_error(path: &str) -> bool {
    path == concat!(env!("CARGO_CRATE_NAME"), "::php_error::trigger_error")
        || path == "trigger_error"
}

/// The frames of the Rust call stack, innermost first: path, file, line.
fn rust_frames() -> Vec<(String, Option<String>, Option<i64>)> {
    let backtrace = backtrace::Backtrace::new();
    backtrace
        .frames()
        .iter()
        .flat_map(backtrace::BacktraceFrame::symbols)
        .filter_map(|symbol| {
            frame_path(symbol).map(|path| {
                (
                    path,
                    symbol
                        .filename()
                        .map(|file| file.to_string_lossy().into_owned()),
                    symbol.lineno().map(i64::from),
                )
            })
        })
        .collect()
}

/// The index of the `>` that closes the `<` at `open`, skipping the `>`
/// of `->`.
fn closing_angle(path: &str, open: usize) -> Option<usize> {
    let bytes = path.as_bytes();
    let mut depth = 0_usize;
    for (index, &byte) in bytes.iter().enumerate().skip(open) {
        match byte {
            b'<' => depth += 1,
            b'>' if index > 0 && bytes.get(index - 1) == Some(&b'-') => {}
            b'>' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// A path without its generic arguments: `a::f::<T>` and `a::S<T>` are
/// `a::f` and `a::S`.
fn without_generics(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(open) = rest.find('<') {
        out.push_str(rest[..open].strip_suffix("::").unwrap_or(&rest[..open]));
        rest = closing_angle(rest, open).map_or("", |close| &rest[close + 1..]);
    }
    out.push_str(rest);
    out
}

/// The class and function of a frame path. A method of a type, `<T>::f`
/// or `<T as Trait>::f`, has the type as its class and its last segment as
/// its function; any other path is a function without a class. Generic
/// arguments are left out.
fn split_path(path: &str) -> (Option<String>, String) {
    let (self_type, rest) = if path.starts_with('<') {
        closing_angle(path, 0).map_or((None, path), |close| {
            let inner = &path[1..close];
            // `T as Trait`: the ` as ` outside of generic arguments.
            let mut depth = 0_i32;
            let mut end = inner.len();
            for (index, character) in inner.char_indices() {
                match character {
                    '<' => depth += 1,
                    '>' if !inner[..index].ends_with('-') => depth -= 1,
                    ' ' if depth == 0 && inner[index..].starts_with(" as ") => {
                        end = index;
                        break;
                    }
                    _ => {}
                }
            }
            let rest = &path[close + 1..];
            (
                Some(without_generics(&inner[..end])),
                rest.strip_prefix("::").unwrap_or(rest),
            )
        })
    } else {
        (None, path)
    };
    let rest = without_generics(rest);
    match self_type {
        // `T::f` and `T::f::{closure}`: the type is the class.
        Some(self_type) => {
            let function = rest
                .rsplit_once("::")
                .map_or(rest.as_str(), |(_, last)| last);
            (Some(self_type), function.to_owned())
        }
        // A function outside of a type, like PHP's `Acme\tester`, has no
        // class and its whole path as its name.
        None => (None, rest),
    }
}

/// Whether a frame belongs to the machinery that reads the stack or
/// handles the error.
fn is_internal(path: &str) -> bool {
    // A method's path can be `<Type>::method`.
    let path = path.strip_prefix('<').unwrap_or(path);
    [
        "backtrace::",
        "std::",
        "core::",
        "alloc::",
        "php2rs_compatibility_tools::",
        concat!(env!("CARGO_CRATE_NAME"), "::php_error::"),
        concat!(env!("CARGO_CRATE_NAME"), "::error_handler::"),
    ]
    .iter()
    .any(|prefix| path.starts_with(prefix))
}

/// `debug_backtrace(DEBUG_BACKTRACE_IGNORE_ARGS)` as an error handler
/// sees it: the calls from the one that raised the error (the
/// `trigger_error` call) outwards, innermost first, without arguments.
pub fn debug_backtrace() -> Vec<Frame> {
    let frames = rust_frames();
    let is_trigger = |index: &usize| {
        frames
            .get(*index)
            .is_some_and(|(path, _, _)| is_trigger_error(path))
    };
    let start = (0..frames.len())
        .find(is_trigger)
        // With line tables only, the shared `trigger_error()` that ours
        // calls has the same name.
        .map(|index| Some(index + 1).filter(is_trigger).unwrap_or(index))
        .or_else(|| frames.iter().position(|(path, _, _)| !is_internal(path)))
        .unwrap_or(frames.len());
    let frames = &frames[start..];
    frames
        .iter()
        .enumerate()
        .map(|(index, (path, _, _))| {
            // PHP's file and line are where the function was called: the
            // position in the next frame out.
            let (file, line) = frames
                .get(index + 1)
                .map_or((None, None), |(_, file, line)| (file.clone(), *line));
            let (class, function) = if is_trigger_error(path) {
                (None, "trigger_error".to_owned())
            } else {
                split_path(path)
            };
            Frame {
                file,
                line,
                call_type: class.as_ref().map(|_| "::".to_owned()),
                class,
                function,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use php2rs_compatibility_tools::value::{PhpArray, Value, json};

    use super::{
        E_ALL, E_COMPILE_ERROR, E_COMPILE_WARNING, E_CORE_ERROR, E_CORE_WARNING, E_DEPRECATED,
        E_ERROR, E_NOTICE, E_PARSE, E_RECOVERABLE_ERROR, E_USER_DEPRECATED, E_USER_ERROR,
        E_USER_NOTICE, E_USER_WARNING, E_WARNING, restore_error_handler, set_error_handler,
        trigger_error,
    };

    /// What `oracle/recorders/php_error.php` prints, from this module.
    fn actual() -> Value {
        let mut constants = PhpArray::new();
        for (name, value) in [
            ("E_ERROR", E_ERROR),
            ("E_WARNING", E_WARNING),
            ("E_PARSE", E_PARSE),
            ("E_NOTICE", E_NOTICE),
            ("E_CORE_ERROR", E_CORE_ERROR),
            ("E_CORE_WARNING", E_CORE_WARNING),
            ("E_COMPILE_ERROR", E_COMPILE_ERROR),
            ("E_COMPILE_WARNING", E_COMPILE_WARNING),
            ("E_USER_ERROR", E_USER_ERROR),
            ("E_USER_WARNING", E_USER_WARNING),
            ("E_USER_NOTICE", E_USER_NOTICE),
            ("E_RECOVERABLE_ERROR", E_RECOVERABLE_ERROR),
            ("E_DEPRECATED", E_DEPRECATED),
            ("E_USER_DEPRECATED", E_USER_DEPRECATED),
            ("E_ALL", E_ALL),
        ] {
            constants.insert(name, Value::Int(value));
        }
        let value_error = trigger_error("x", E_WARNING)
            .map_or_else(|thrown| Value::String(thrown.message), |_| Value::Null);
        let mut raised = Vec::new();
        for level in [
            E_USER_ERROR,
            E_USER_WARNING,
            E_USER_NOTICE,
            E_USER_DEPRECATED,
        ] {
            let errors: Arc<Mutex<Vec<Value>>> = Arc::default();
            let sink = errors.clone();
            set_error_handler(
                Some(Arc::new(move |code, message: &str, _: &str, _| {
                    sink.lock().unwrap().push(Value::Array(PhpArray::list([
                        Value::Int(code),
                        message.into(),
                    ])));
                    Ok(true)
                })),
                E_ALL,
            );
            let result = trigger_error("Foo", level).unwrap();
            restore_error_handler();
            let errors = errors.lock().unwrap().clone();
            raised.push(Value::Array(PhpArray::list([
                Value::Int(level),
                Value::Bool(result),
                Value::Array(PhpArray::list(errors)),
            ])));
        }
        let mut out = PhpArray::new();
        out.insert("constants", Value::Array(constants));
        out.insert("value_error", value_error);
        out.insert("raised", Value::Array(PhpArray::list(raised)));
        Value::Array(out)
    }

    #[test]
    fn matches_the_recorded_vectors() {
        let data = include_str!("../tests/data/php_error.json");
        let recorded = json::decode_assoc(data.as_bytes(), 512, false).ok();
        assert_eq!(Some(actual()), recorded);
    }
}

#[cfg(test)]
mod split_path_tests {
    use rstest::rstest;

    use super::split_path;

    #[rstest]
    #[case::function("acme::tester", (None, "acme::tester"))]
    #[case::closure("acme::tester::{closure}", (None, "acme::tester::{closure}"))]
    #[case::method("<acme::Tester>::test", (Some("acme::Tester"), "test"))]
    #[case::trait_method(
        "<acme::Tester<u8> as acme::Run<()>>::run",
        (Some("acme::Tester"), "run")
    )]
    #[case::turbofish("acme::run::<acme::Tester<u8>>", (None, "acme::run"))]
    #[case::fn_pointer(
        "<fn() -> core::result::Result<(), u8> as core::ops::function::FnOnce<()>>::call_once",
        (Some("fn() -> core::result::Result"), "call_once")
    )]
    #[case::method_closure("<acme::Tester>::test::{closure}", (Some("acme::Tester"), "{closure}"))]
    fn splits(#[case] path: &str, #[case] expected: (Option<&str>, &str)) {
        let (class, function) = split_path(path);
        assert_eq!((class.as_deref(), function.as_str()), expected);
    }
}
