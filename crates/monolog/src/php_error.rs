//! PHP's error functions, which `ErrorHandler` hooks into:
//! `set_error_handler()`, `restore_error_handler()`, `trigger_error()`,
//! `error_reporting()`, `error_get_last()` and `debug_backtrace()`.
//!
//! Rust has no PHP errors. Code raises one with [`trigger_error`], which
//! takes its file and line from the caller (`#[track_caller]`), and an
//! error handler receives it as PHP's would. Each thread has its own
//! handlers and settings, as PHP has one request per process. With no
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
//! These belong in php2rust-value; they live here until it has them.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a handler is shared by the handler stack and its previous-handler holders, as PHP shares closures"
)]

use std::cell::{Cell, RefCell};
use std::panic::Location;
use std::sync::Arc;

use php_value::Thrown;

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
/// int $errline): bool`.
pub type ErrorHandlerFn = Arc<dyn Fn(i64, &str, &str, i64) -> bool + Send + Sync>;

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

thread_local! {
    /// The handlers `set_error_handler()` installed, last on top, with
    /// their error levels; `None` is "no handler".
    static HANDLERS: RefCell<Vec<(Option<ErrorHandlerFn>, i64)>> = const { RefCell::new(Vec::new()) };
    /// `error_reporting()`.
    static REPORTING: Cell<i64> = const { Cell::new(E_ALL) };
    /// `error_get_last()`.
    static LAST: RefCell<Option<LastError>> = const { RefCell::new(None) };
    /// Whether a handler is running.
    static IN_HANDLER: Cell<bool> = const { Cell::new(false) };
}

/// `set_error_handler($callback, $error_levels)`: the previous handler,
/// or `None` when there was none.
pub fn set_error_handler(
    handler: Option<ErrorHandlerFn>,
    error_levels: i64,
) -> Option<ErrorHandlerFn> {
    HANDLERS.with_borrow_mut(|handlers| {
        let previous = handlers.last().and_then(|(handler, _)| handler.clone());
        handlers.push((handler, error_levels));
        previous
    })
}

/// `restore_error_handler()`: the handler before the last one is back.
pub fn restore_error_handler() -> bool {
    HANDLERS.with_borrow_mut(|handlers| {
        handlers.pop();
    });
    true
}

/// `error_reporting()`.
pub fn error_reporting() -> i64 {
    REPORTING.get()
}

/// `error_reporting($error_level)`: the old level.
pub fn set_error_reporting(error_level: i64) -> i64 {
    REPORTING.replace(error_level)
}

/// `error_get_last()`.
pub fn error_get_last() -> Option<LastError> {
    LAST.with_borrow(Clone::clone)
}

/// `error_clear_last()`.
pub fn error_clear_last() {
    LAST.set(None);
}

/// `trigger_error($message, $error_level)`: raises a user error at the
/// caller's file and line.
///
/// A level other than the four `E_USER_*` is PHP's `ValueError`. As in
/// PHP 8.4, `E_USER_ERROR` first raises an `E_DEPRECATED` error.
#[track_caller]
#[inline(never)]
pub fn trigger_error(message: &str, error_level: i64) -> Result<bool, Thrown> {
    if ![
        E_USER_ERROR,
        E_USER_WARNING,
        E_USER_NOTICE,
        E_USER_DEPRECATED,
    ]
    .contains(&error_level)
    {
        return Err(Thrown::new(
            "ValueError",
            "trigger_error(): Argument #2 ($error_level) must be one of E_USER_ERROR, E_USER_WARNING, E_USER_NOTICE, or E_USER_DEPRECATED",
            0,
        ));
    }
    let location = Location::caller();
    if error_level == E_USER_ERROR {
        raise(
            E_DEPRECATED,
            "Passing E_USER_ERROR to trigger_error() is deprecated since 8.4, throw an exception or call exit with a string message instead",
            location.file(),
            i64::from(location.line()),
        );
    }
    raise(
        error_level,
        message,
        location.file(),
        i64::from(location.line()),
    );
    Ok(true)
}

/// A fatal error of the engine, such as an `E_COMPILE_ERROR`: no error
/// handler gets it, only `error_get_last()` in a shutdown function shows
/// it. The program itself stops, or not, as its code says.
#[track_caller]
pub fn fatal_error(error_level: i64, message: &str) {
    let location = Location::caller();
    LAST.set(Some(LastError {
        error_type: error_level,
        message: message.to_owned(),
        file: location.file().to_owned(),
        line: i64::from(location.line()),
    }));
}

/// Sends an error to the handler, or to the standard handler.
fn raise(error_level: i64, message: &str, file: &str, line: i64) {
    let callback = HANDLERS.with_borrow(|handlers| {
        handlers
            .last()
            .and_then(|(handler, levels)| handler.clone().filter(|_| levels & error_level != 0))
    });
    let handled = match callback {
        Some(callback) if !IN_HANDLER.get() => {
            IN_HANDLER.set(true);
            let answer = callback(error_level, message, file, line);
            IN_HANDLER.set(false);
            answer
        }
        _ => false,
    };
    if !handled {
        LAST.set(Some(LastError {
            error_type: error_level,
            message: message.to_owned(),
            file: file.to_owned(),
            line,
        }));
    }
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
    path == "monolog::php_error::trigger_error" || path == "trigger_error"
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
    [
        "backtrace::",
        "std::",
        "core::",
        "monolog::php_error::",
        "monolog::error_handler::",
    ]
    .iter()
    .any(|prefix| path.starts_with(prefix))
        || path.starts_with("<monolog::error_handler::")
}

/// `debug_backtrace(DEBUG_BACKTRACE_IGNORE_ARGS)` as an error handler
/// sees it: the calls from the one that raised the error (the
/// `trigger_error` call) outwards, innermost first, without arguments.
pub fn debug_backtrace() -> Vec<Frame> {
    let frames = rust_frames();
    let start = frames
        .iter()
        .position(|(path, _, _)| is_trigger_error(path))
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

    use php_value::{PhpArray, Value, json};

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
                    true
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
