//! ErrorHandlerTest.php at monolog/monolog 3.14.0. Errors are raised
//! with `php_error::trigger_error()`; each test runs on its own thread,
//! which has its own error handlers, as a PHP test has its own process
//! state. Panic hooks are process-wide, so the tests that set one take a
//! lock and put the default hook back.
//!
//! PHP 8.4 raises an `E_DEPRECATED` error before each `E_USER_ERROR`
//! from `trigger_error()`. Run on PHP 8.4.27, upstream's testHandleError
//! and testFatalHandlerAttachesStackTrace fail on that extra record; the
//! ports assert what PHP 8.4.27 gives, the deprecation record included.
//!
//! Upstream: monolog/monolog tests/Monolog/ErrorHandlerTest.php

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::{panic, thread};

use php2rs_compatibility_tools::value::{
    Key, PhpArray, Thrown, Value, error_handler as shared, ops,
};
use php2rs_php_fig_log::LogLevel;
use php2rs_seldaek_monolog::error_handler::{ErrorHandler, PreviousErrorHandler};
use php2rs_seldaek_monolog::formatter::{FormatterInterface, LineFormatter};
use php2rs_seldaek_monolog::handler::TestHandler;
use php2rs_seldaek_monolog::php_error::{
    self, E_ALL, E_COMPILE_ERROR, E_COMPILE_WARNING, E_CORE_ERROR, E_CORE_WARNING, E_DEPRECATED,
    E_ERROR, E_NOTICE, E_PARSE, E_RECOVERABLE_ERROR, E_USER_DEPRECATED, E_USER_ERROR,
    E_USER_NOTICE, E_USER_WARNING, E_WARNING, ErrorHandlerFn,
};
use php2rs_seldaek_monolog::throwable::ThrowableObject;
use php2rs_seldaek_monolog::{Level, Logger, SharedMonologLogger};
use rstest::rstest;

use crate::support::test_handler;

/// The tests that set a panic hook.
static PANIC_HOOK: Mutex<()> = Mutex::new(());

/// `new Logger('test', [$handler = new TestHandler])`.
fn logger() -> (SharedMonologLogger, Arc<TestHandler>) {
    let handler = test_handler();
    let logger = Logger::new("test");
    logger.push_handler(handler.clone());
    (Arc::new(logger), handler)
}

/// PHPUnit's error handler, which the tests put in place first.
fn phpunit_handler() -> ErrorHandlerFn {
    Arc::new(|_, _: &str, _: &str, _| Ok(true))
}

/// `triggerNestedError($code)`.
fn trigger_nested_error(code: i64) {
    php_error::trigger_error("Foo", code).unwrap();
}

fn exception(context: &PhpArray) -> Option<&ThrowableObject> {
    context
        .get(&Key::from("exception"))
        .and_then(ThrowableObject::of)
}

#[rstest]
fn testRegister() {
    let (logger, _handler) = logger();
    let error_handler = ErrorHandler::register(logger, None, None, None);
    assert!(format!("{error_handler:?}").starts_with("ErrorHandler"));
}

#[rstest]
fn testHandleError() {
    let (logger, handler) = logger();
    let error_handler = ErrorHandler::new(logger);
    let prev_handler = phpunit_handler();
    php_error::set_error_handler(Some(prev_handler.clone()), E_ALL);

    error_handler.register_error_handler(BTreeMap::new(), true, -1, true);
    let previous_is_prev = matches!(
        error_handler.previous_error_handler(),
        Some(PreviousErrorHandler::Handler(previous)) if Arc::ptr_eq(&previous, &prev_handler)
    );

    error_handler.register_error_handler(
        BTreeMap::from([(E_USER_NOTICE, LogLevel::Emergency)]),
        false,
        -1,
        true,
    );
    php_error::trigger_error("Foo", E_USER_ERROR).unwrap();
    let records = handler.get_records();
    let after_error = (
        records.len(),
        handler.has_records(Level::Error).unwrap(),
        records
            .iter()
            .any(|record| record.context.contains_key(&Key::from("exception"))),
    );
    php_error::trigger_error("Foo", E_USER_NOTICE).unwrap();
    let after_notice = (
        handler.get_records().len(),
        handler.has_records(Level::Emergency).unwrap(),
        handler.has_records(Level::Notice).unwrap(),
    );
    // Upstream: 1 record, then 2 and no notice; PHP 8.4.27 adds the
    // E_USER_ERROR deprecation as a notice.
    assert_eq!(
        (previous_is_prev, after_error, after_notice),
        (true, (2, true, false), (3, true, true))
    );
}

#[rstest]
fn testCaptureStackTraces() {
    let (logger, handler) = logger();
    let error_handler = ErrorHandler::new(logger);
    php_error::set_error_handler(Some(phpunit_handler()), E_ALL);
    error_handler.register_error_handler(BTreeMap::new(), false, -1, true);
    error_handler.capture_stack_traces(true, E_ALL);

    trigger_nested_error(E_USER_WARNING);

    let record = &handler.get_records()[0];
    let exception = exception(&record.context).unwrap();
    let trace = exception.trace();
    assert_eq!(
        (
            exception.class(),
            exception.message(),
            exception.severity(),
            exception.file(),
            trace[0].function.as_str(),
            trace[1].function.clone(),
            // A function outside of a type has no class, as in PHP.
            trace[1].class.is_none(),
            trace.iter().any(|frame| frame
                .class
                .as_deref()
                .is_some_and(|class| class.contains("error_handler::ErrorHandler"))),
        ),
        (
            "ErrorException",
            "Foo".to_owned(),
            Some(E_USER_WARNING),
            file!(),
            "trigger_error",
            format!("{}::trigger_nested_error", module_path!()),
            true,
            false,
        )
    );
}

#[rstest]
fn testCaptureStackTracesAreRenderedByFormatters() {
    let (logger, handler) = logger();
    let error_handler = ErrorHandler::new(logger);
    php_error::set_error_handler(Some(phpunit_handler()), E_ALL);
    error_handler.register_error_handler(BTreeMap::new(), false, -1, true);
    error_handler.capture_stack_traces(true, E_ALL);

    trigger_nested_error(E_USER_WARNING);

    let mut formatter = LineFormatter::default();
    formatter.include_stacktraces(true, None);
    let output = formatter.format(&handler.get_records()[0]).unwrap();
    let output = match output {
        Value::String(output) => output.to_string_lossy().into_owned(),
        _ => String::new(),
    };
    assert_eq!(
        (
            output.contains("[stacktrace]"),
            output.contains("trigger_nested_error()"),
            output.contains("handle_error"),
        ),
        (true, true, false)
    );
}

#[rstest]
fn testCaptureStackTracesOnlyForGivenErrorTypes() {
    let (logger, handler) = logger();
    let error_handler = ErrorHandler::new(logger);
    php_error::set_error_handler(Some(phpunit_handler()), E_ALL);
    error_handler.register_error_handler(BTreeMap::new(), false, -1, true);
    error_handler.capture_stack_traces(true, E_USER_WARNING);

    php_error::trigger_error("Foo", E_USER_WARNING).unwrap();
    php_error::trigger_error("Bar", E_USER_NOTICE).unwrap();
    error_handler.capture_stack_traces(false, E_ALL);
    php_error::trigger_error("Baz", E_USER_WARNING).unwrap();

    let records = handler.get_records();
    assert_eq!(
        records
            .iter()
            .map(|record| exception(&record.context).is_some())
            .collect::<Vec<_>>(),
        vec![true, false, false]
    );
}

#[rstest]
fn testFatalHandlerAttachesStackTrace() {
    let (logger, handler) = logger();
    let error_handler = ErrorHandler::new(logger);
    php_error::set_error_handler(Some(phpunit_handler()), E_ALL);
    error_handler.register_error_handler(BTreeMap::new(), false, -1, true);
    error_handler.register_fatal_handler(None, 20);

    // fatal errors are only reported by the fatal handler, to avoid
    // duplicate log entries; PHP 8.4.27 logs the E_USER_ERROR deprecation.
    trigger_nested_error(E_USER_ERROR);
    let before = handler.get_records().len();

    error_handler.handle_fatal_error();

    let record = &handler.get_records()[1];
    let exception = exception(&record.context).unwrap();
    let trace = Value::Array(PhpArray::list(
        exception
            .trace()
            .iter()
            .map(|frame| Value::Array(frame.to_array())),
    ));
    assert_eq!(
        (
            before,
            exception.severity(),
            exception.message(),
            record.context.get(&Key::from("trace")) == Some(&trace),
            exception.trace()[0].function.as_str(),
        ),
        (
            1,
            Some(E_USER_ERROR),
            "Foo".to_owned(),
            true,
            "trigger_error"
        )
    );
}

#[rstest]
#[case::default_level(None, 10, " ".repeat(1024 * 10), LogLevel::Alert)]
#[case::debug_level(Some(LogLevel::Debug), 15, " ".repeat(1024 * 15), LogLevel::Debug)]
fn testFatalHandler(
    #[case] level: Option<LogLevel>,
    #[case] reserved_memory_size: usize,
    #[case] expected_reserved_memory: String,
    #[case] expected_fatal_level: LogLevel,
) {
    let (logger, _handler) = logger();
    let error_handler = ErrorHandler::new(logger);
    error_handler.register_fatal_handler(level, reserved_memory_size);
    assert_eq!(
        (
            error_handler.has_fatal_error_handler(),
            error_handler.reserved_memory(),
            error_handler.fatal_level(),
        ),
        (true, Some(expected_reserved_memory), expected_fatal_level)
    );
}

#[rstest]
fn testHandleException() {
    let _guard = PANIC_HOOK.lock().unwrap();
    let (logger, _handler) = logger();
    let error_handler = ErrorHandler::new(logger);

    let map = vec![
        ("Monolog\\CustomTestException".to_owned(), LogLevel::Debug),
        ("TypeError".to_owned(), LogLevel::Notice),
        ("Throwable".to_owned(), LogLevel::Warning),
    ];
    error_handler.register_exception_handler(map.clone(), false);
    let mut expected = map;
    expected.push(("ParseError".to_owned(), LogLevel::Critical));
    let level_map = error_handler.uncaught_exception_level_map();

    error_handler.register_exception_handler(Vec::new(), true);
    let has_previous = error_handler.has_previous_exception_handler();

    drop(panic::take_hook());
    assert_eq!((level_map, has_previous), (expected, true));
}

/// A panic, Rust's uncaught exception, goes to the hook.
#[rstest]
fn panic_is_logged_as_uncaught_exception() {
    let _guard = PANIC_HOOK.lock().unwrap();
    let (logger, handler) = logger();
    let error_handler = ErrorHandler::new(logger);
    error_handler.register_exception_handler(Vec::new(), false);

    let line = i64::from(line!()) + 1;
    let joined = thread::spawn(|| panic!("boom")).join();

    drop(panic::take_hook());
    let records = handler.get_records();
    assert_eq!(
        (
            joined.is_err(),
            records.len(),
            records[0].level,
            records[0].message.clone(),
        ),
        (
            true,
            1,
            Level::Error,
            format!(
                "Uncaught Exception Error: \"boom\" at {} line {line}",
                file!()
            ),
        )
    );
}

#[rstest]
#[case::e_error(E_ERROR, "E_ERROR")]
#[case::e_warning(E_WARNING, "E_WARNING")]
#[case::e_parse(E_PARSE, "E_PARSE")]
#[case::e_notice(E_NOTICE, "E_NOTICE")]
#[case::e_core_error(E_CORE_ERROR, "E_CORE_ERROR")]
#[case::e_core_warning(E_CORE_WARNING, "E_CORE_WARNING")]
#[case::e_compile_error(E_COMPILE_ERROR, "E_COMPILE_ERROR")]
#[case::e_compile_warning(E_COMPILE_WARNING, "E_COMPILE_WARNING")]
#[case::e_user_error(E_USER_ERROR, "E_USER_ERROR")]
#[case::e_user_warning(E_USER_WARNING, "E_USER_WARNING")]
#[case::e_user_notice(E_USER_NOTICE, "E_USER_NOTICE")]
#[case::e_strict(2048, "E_STRICT")]
#[case::e_recoverable_error(E_RECOVERABLE_ERROR, "E_RECOVERABLE_ERROR")]
#[case::e_deprecated(E_DEPRECATED, "E_DEPRECATED")]
#[case::e_user_deprecated(E_USER_DEPRECATED, "E_USER_DEPRECATED")]
#[case::e_all(E_ALL, "Unknown PHP error")]
fn testCodeToString(#[case] code: i64, #[case] expected: &str) {
    assert_eq!(ErrorHandler::code_to_string(code), expected);
}

/// The scripts of `provideFatalErrors()`: whether an error handler that
/// handles all errors is installed, a user error, a fatal error.
#[rstest]
#[case::user_error(false, true, false, &["Fatal Error (E_USER_ERROR): Foo"])]
#[case::handled_user_error(true, true, false, &["Fatal Error (E_USER_ERROR): Foo"])]
#[case::fatal_error(
    false,
    false,
    true,
    &["Fatal Error (E_COMPILE_ERROR): Class Bar cannot extend interface Foo"]
)]
#[case::fatal_error_after_a_handled_user_error(
    true,
    true,
    true,
    &[
        "Fatal Error (E_COMPILE_ERROR): Class Bar cannot extend interface Foo",
        "Fatal Error (E_USER_ERROR): Foo",
    ]
)]
fn testFatalHandlerLogsEachFatalErrorOnce(
    #[case] previous_handler: bool,
    #[case] user_error: bool,
    #[case] fatal_error: bool,
    #[case] expected: &[&str],
) {
    php_error::set_error_reporting(E_ALL & !E_DEPRECATED);
    if previous_handler {
        php_error::set_error_handler(Some(phpunit_handler()), E_ALL);
    }
    let (logger, handler) = logger();
    let error_handler = ErrorHandler::new(logger);
    error_handler.register_error_handler(BTreeMap::new(), true, -1, true);
    error_handler.register_fatal_handler(None, 20);

    if user_error {
        trigger_nested_error(E_USER_ERROR);
    }
    if fatal_error {
        php_error::fatal_error(E_COMPILE_ERROR, "Class Bar cannot extend interface Foo");
    }
    error_handler.handle_fatal_error();

    let messages: Vec<String> = handler
        .get_records()
        .into_iter()
        .map(|record| record.message)
        .collect();
    assert_eq!(expected, messages);
}

/// The errors of the other ports, raised with the shared `error_handler`
/// module, reach the logger with the position of the code that raised them
/// (no upstream test).
#[rstest]
fn an_error_of_another_port_is_logged() {
    let (logger, handler) = logger();
    let error_handler = ErrorHandler::new(logger);
    error_handler.register_error_handler(BTreeMap::new(), true, -1, true);
    error_handler.register_fatal_handler(None, 20);

    shared::warning("no such file").unwrap();
    let _ = shared::trigger_error("stop", E_USER_ERROR);
    error_handler.handle_fatal_error();
    php_error::restore_error_handler();

    let records = handler.get_records();
    let messages: Vec<&str> = records
        .iter()
        .map(|record| record.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "E_WARNING: no such file",
            "E_DEPRECATED: Passing E_USER_ERROR to trigger_error() is deprecated since 8.4, throw an exception or call exit with a string message instead",
            "Fatal Error (E_USER_ERROR): stop",
        ]
    );
    let context = &records[0].context;
    let file = context.get(&Key::from("file")).unwrap();
    assert!(
        ops::to_string(file)
            .unwrap()
            .to_string_lossy()
            .ends_with("error_handler_test.rs"),
        "{file:?}"
    );
}

/// The error handler that Monolog replaces can be one of another port, and
/// an error raised here reaches a handler that is set there (no upstream
/// test).
#[rstest]
#[case::called(true, 1)]
#[case::not_called(false, 0)]
fn the_previous_handler_of_another_port(#[case] call_previous: bool, #[case] calls: usize) {
    let messages = Rc::new(RefCell::new(Vec::new()));
    let sink = messages.clone();
    shared::set_error_handler(
        Some(shared::Handler::new(move |error| {
            sink.borrow_mut()
                .push(error.message.to_string_lossy().into_owned());
            Err(Thrown::new("ErrorException", "thrown", 0))
        })),
        E_ALL,
    );
    let (logger, _handler) = logger();
    ErrorHandler::new(logger).register_error_handler(BTreeMap::new(), call_previous, -1, true);
    let answer = php_error::trigger_error("Foo", E_USER_NOTICE);
    assert_eq!(answer.is_err(), call_previous);
    assert_eq!(messages.borrow().len(), calls);

    php_error::restore_error_handler();
    messages.borrow_mut().clear();
    php_error::trigger_error("Bar", E_USER_NOTICE).unwrap_err();
    assert_eq!(*messages.borrow(), ["Bar"]);
    shared::restore_error_handler();
}

/// `error_get_last()` is the last error, wherever it was raised (no
/// upstream test).
#[rstest]
fn the_last_error_of_all_ports() {
    php_error::error_clear_last();
    assert_eq!(php_error::error_get_last(), None);
    let line = line!() + 1;
    php_error::trigger_error("here", E_USER_NOTICE).unwrap();
    let last = php_error::error_get_last().unwrap();
    assert_eq!(
        (last.message.as_str(), last.file.as_str(), last.line),
        ("here", file!(), i64::from(line))
    );
    shared::warning("there").unwrap();
    let last = php_error::error_get_last().unwrap();
    assert_eq!(
        (last.error_type, last.message.as_str()),
        (E_WARNING, "there")
    );
    php_error::fatal_error(E_COMPILE_ERROR, "stop");
    assert_eq!(php_error::error_get_last().unwrap().message, "stop");
}
