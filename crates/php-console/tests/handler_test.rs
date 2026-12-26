//! HandlerTest.php at php-console/php-console 3.1.8. PHP replaces the
//! connector of the singleton; here each test has a handler for a
//! connector with an active client, and reads the messages it keeps. An
//! error takes its level from PHP's constants, so a test that calls
//! `handleError()` with no arguments has a warning here.
//!
//! Upstream: php-console/php-console test/Test/HandlerTest.php

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::error_handler::{
    self, E_ALL, E_USER_NOTICE, Error, ErrorLevel, Handler as ErrorsHandler, error_reporting,
    set_error_handler, set_error_reporting, silence,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rs_php_console_php_console::dispatcher::IgnoreTraceCalls;
use php2rs_php_console_php_console::{
    DebugMessage, ERRORS_RECURSION_LIMIT, ErrorMessage, Handler, Message, SharedConnector,
    TraceCall, restore_exception_handler, set_exception_handler, uncaught_exception,
};
use rstest::{fixture, rstest};

use crate::support::active_connector;

const FILE: &str = "/app/test/Test/HandlerTest.php";
/// `E_STRICT`.
const E_STRICT: i64 = 2048;

struct Setup {
    connector: SharedConnector,
    handler: Handler,
}

/// `setUp()`.
#[fixture]
fn setup() -> Setup {
    let connector = active_connector();
    Handler::set_instance(Some(Handler::new(connector.clone())));
    Setup {
        connector,
        handler: Handler::get_instance().unwrap(),
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        Handler::set_instance(None);
        set_error_reporting(E_ALL);
        error_handler::error_clear_last();
        for _ in 0..3 {
            error_handler::restore_error_handler();
            restore_exception_handler();
        }
    }
}

impl Setup {
    fn errors(&self) -> Vec<ErrorMessage> {
        self.connector
            .messages()
            .into_iter()
            .filter_map(|message| match message {
                Message::Error(message) => Some(message),
                Message::Debug(_) => None,
            })
            .collect()
    }
}

/// `new \Exception($message, $code)`, thrown in this file by the test.
#[derive(Debug, Clone)]
struct TestException {
    message: &'static str,
    code: i64,
}

impl PhpObject for TestException {
    fn class(&self) -> &'static str {
        "Exception"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name {
            "getMessage" => self.message.into(),
            "getCode" => Value::Int(self.code),
            "getFile" => FILE.into(),
            "getLine" => Value::Int(12),
            "getTrace" => Value::Array(PhpArray::list([Value::Array(frame(
                "PhpConsole\\Test\\HandlerTest",
                "test",
                "/app/vendor/phpunit/TestCase.php",
                10,
            ))])),
            "getPrevious" => Value::Null,
            _ => return None,
        }))
    }
}

fn new_exception() -> Value {
    Value::new_object(TestException {
        message: "",
        code: 0,
    })
}

fn frame(class: &str, function: &str, file: &str, line: i64) -> PhpArray {
    let mut frame = PhpArray::new();
    frame.insert("file", file.into());
    frame.insert("line", Value::Int(line));
    frame.insert("function", function.into());
    frame.insert("class", class.into());
    frame.insert("type", "->".into());
    frame
}

/// The `debug_backtrace()` in a dispatcher that `Handler::$method()`
/// called from line 7 of the test: the dispatcher's own calls first.
fn backtrace(dispatch: &'static str, method: &'static str) -> Vec<PhpArray> {
    vec![
        frame("PhpConsole\\Dispatcher", dispatch, "/lib/Handler.php", 2),
        frame("PhpConsole\\Handler", method, FILE, 7),
        frame(
            "PhpConsole\\Test\\HandlerTest",
            "test",
            "/app/vendor/phpunit/TestCase.php",
            10,
        ),
    ]
}

fn last_call(trace: Option<&Vec<TraceCall>>) -> String {
    trace.unwrap().last().unwrap().call.clone()
}

fn error(level: ErrorLevel, message: &str) -> Error {
    Error {
        level,
        message: message.into(),
    }
}

fn handle(handler: &Handler, level: ErrorLevel) {
    handler
        .handle_error(&error(level, ""), None, None, &IgnoreTraceCalls::default())
        .unwrap();
}

#[rstest]
fn testGetConnector(setup: Setup) {
    assert!(Arc::ptr_eq(&setup.connector, setup.handler.get_connector()));
}

#[rstest]
fn testIsSingleton(setup: Setup) {
    assert!(setup.handler.same(&Handler::get_instance().unwrap()));
}

const BEFORE_START: &str = "This method can be called only before PhpConsole\\Handler::start()";

#[rstest]
fn testSetHandleErrorsBeforeStartThrowsException(setup: Setup) {
    setup.handler.start().unwrap();
    let thrown = setup.handler.set_handle_errors(true).unwrap_err();
    assert_eq!(
        (thrown.class.as_str(), thrown.message),
        ("Exception", BEFORE_START.into())
    );
}

#[rstest]
fn testSetHandleExceptionsBeforeStartThrowsException(setup: Setup) {
    setup.handler.start().unwrap();
    let thrown = setup.handler.set_handle_exceptions(true).unwrap_err();
    assert_eq!(
        (thrown.class.as_str(), thrown.message),
        ("Exception", BEFORE_START.into())
    );
}

/// The installed handler is known by what it does: it sends the error.
#[rstest]
fn testInitErrorsHandler(setup: Setup) {
    setup.handler.start().unwrap();
    assert_eq!(error_reporting(), E_ALL | E_STRICT);
    let installed = set_error_handler(None, E_ALL).unwrap();
    assert!(
        installed
            .call(&error(ErrorLevel::UserNotice, "text"))
            .unwrap()
    );
    assert_eq!(setup.errors()[0].data, "text".into());
}

#[rstest]
fn testInitExceptionsHandler(setup: Setup) {
    setup.handler.start().unwrap();
    let installed = set_exception_handler(None).unwrap();
    installed(&new_exception()).unwrap();
    assert_eq!(setup.errors()[0].class, "Exception");
}

#[rstest]
fn testDoubleStartThrowsException(setup: Setup) {
    setup.handler.start().unwrap();
    assert!(setup.handler.is_started());
    let thrown = setup.handler.start().unwrap_err();
    assert_eq!(
        (thrown.class.as_str(), thrown.message),
        (
            "Exception",
            "PhpConsole\\Handler is already started, use PhpConsole\\Handler::getInstance()->isStarted() to check it."
                .into()
        )
    );
}

#[rstest]
fn testNoStartNoErrorsHandling(setup: Setup) {
    handle(&setup.handler, ErrorLevel::Warning);
    assert_eq!(setup.connector.messages().len(), 0);
}

#[rstest]
fn testNoStartNoExceptionsHandling(setup: Setup) {
    setup.handler.handle_exception(&new_exception());
    assert_eq!(setup.connector.messages().len(), 0);
}

fn assert_old_errors_handler_calls(handler: &Handler, calls: u32) {
    let old_calls = Rc::new(Cell::new(0));
    let counter = old_calls.clone();
    set_error_handler(
        Some(ErrorsHandler::new(move |_| {
            counter.set(counter.get() + 1);
            Ok(true)
        })),
        E_ALL,
    );
    handler.start().unwrap();
    error_handler::trigger_error("123", E_USER_NOTICE).unwrap();
    assert_eq!(old_calls.get(), calls);
}

fn assert_old_exceptions_handler_calls(handler: &Handler, calls: u32) {
    let old_calls = Rc::new(Cell::new(0));
    let counter = old_calls.clone();
    set_exception_handler(Some(Rc::new(move |_| {
        counter.set(counter.get() + 1);
        Ok(())
    })));
    handler.start().unwrap();
    handler.handle_exception(&new_exception());
    assert_eq!(old_calls.get(), calls);
}

#[rstest]
fn testOldErrorsHandlerIsCalledByDefault(setup: Setup) {
    assert_old_errors_handler_calls(&setup.handler, 1);
    assert_eq!(setup.errors().len(), 1);
}

#[rstest]
fn testOldErrorsHandlerCallDisable(setup: Setup) {
    setup.handler.set_call_old_handlers(false);
    assert_old_errors_handler_calls(&setup.handler, 0);
}

#[rstest]
fn testOldExceptionsHandlerIsCalledByDefault(setup: Setup) {
    assert_old_exceptions_handler_calls(&setup.handler, 1);
}

#[rstest]
fn testOldExceptionsHandlerCallDisable(setup: Setup) {
    setup.handler.set_call_old_handlers(false);
    assert_old_exceptions_handler_calls(&setup.handler, 0);
}

#[rstest]
fn testHandleErrorData(setup: Setup) {
    setup
        .connector
        .get_errors_dispatcher()
        .set_backtrace(Box::new(|| backtrace("dispatchError", "handleError")));
    setup.handler.start().unwrap();
    setup
        .handler
        .handle_error(
            &error(ErrorLevel::UserWarning, "err"),
            Some(FILE),
            Some(7),
            &IgnoreTraceCalls::default(),
        )
        .unwrap();
    let errors = setup.errors();
    assert_eq!(errors.len(), 1);
    assert_eq!(
        (
            &errors[0].code,
            errors[0].class.as_str(),
            &errors[0].data,
            errors[0].file.as_deref(),
            errors[0].line
        ),
        (
            &Value::Int(512),
            "E_USER_WARNING",
            &"err".into(),
            Some(FILE),
            Some(7)
        )
    );
    assert!(last_call(errors[0].trace.as_ref()).contains("HandlerTest->test"));
}

#[rstest]
fn testHandleExceptionData(setup: Setup) {
    setup.handler.start().unwrap();
    let exception = Value::new_object(TestException {
        message: "exception_test",
        code: 100,
    });
    setup.handler.handle_exception(&exception);
    let errors = setup.errors();
    assert_eq!(errors.len(), 1);
    assert_eq!(
        (
            &errors[0].code,
            errors[0].class.as_str(),
            &errors[0].data,
            errors[0].file.as_deref(),
            errors[0].line
        ),
        (
            &Value::Int(100),
            "Exception",
            &"exception_test".into(),
            Some(FILE),
            Some(12)
        )
    );
    assert!(last_call(errors[0].trace.as_ref()).contains("HandlerTest->test"));
}

#[rstest]
fn testHandleDebug(setup: Setup) {
    setup.handler.start().unwrap();
    let dispatcher = setup.handler.get_connector().get_debug_dispatcher();
    dispatcher.set_detect_trace_and_source(true);
    dispatcher.set_backtrace(Box::new(|| backtrace("dispatchDebug", "debug")));
    setup.handler.debug(
        &"data".into(),
        &"t.a.g.s".into(),
        &IgnoreTraceCalls::default(),
    );
    let messages = setup.connector.messages();
    let [Message::Debug(message)] = messages.as_slice() else {
        panic!("one debug message: {messages:?}");
    };
    let DebugMessage {
        data,
        tags,
        file,
        line,
        trace,
    } = message;
    assert_eq!(
        (data, tags.as_deref(), file.as_deref(), *line),
        (
            &"data".into(),
            Some(["t", "a", "g", "s"].map(str::to_owned).as_slice()),
            Some(FILE),
            Some(7)
        )
    );
    assert!(last_call(trace.as_ref()).contains("HandlerTest->test"));
}

#[rstest]
fn testRecursiveErrorsHandlingLimit(setup: Setup) {
    let handler = setup.handler.clone();
    set_error_handler(
        Some(ErrorsHandler::new(move |_| {
            handle(&handler, ErrorLevel::Warning);
            Ok(true)
        })),
        E_ALL,
    );
    setup
        .connector
        .get_errors_dispatcher()
        .set_ignore_repeated_source(false);
    setup.handler.start().unwrap();
    handle(&setup.handler, ErrorLevel::Warning);
    assert_eq!(
        setup.errors().len(),
        usize::try_from(ERRORS_RECURSION_LIMIT).unwrap()
    );
}

/// Once with an old handler that handles a new exception, as upstream,
/// and once with one that throws it.
#[rstest]
#[case::handled(false)]
#[case::thrown(true)]
fn testRecursiveExceptionsHandlingLimit(setup: Setup, #[case] throws: bool) {
    let handler = setup.handler.clone();
    set_exception_handler(Some(Rc::new(move |_| {
        if throws {
            return Err(Thrown::new("Exception", "", 0));
        }
        handler.handle_exception(&new_exception());
        Ok(())
    })));
    setup
        .connector
        .get_errors_dispatcher()
        .set_ignore_repeated_source(false);
    setup.handler.start().unwrap();
    setup.handler.handle_exception(&new_exception());
    assert_eq!(
        setup.errors().len(),
        usize::try_from(ERRORS_RECURSION_LIMIT).unwrap()
    );
}

#[rstest]
fn testSetErrorsHandlerLevelBeforeStartThrowsException(setup: Setup) {
    setup.handler.start().unwrap();
    let thrown = setup
        .handler
        .set_errors_handler_level(E_USER_NOTICE)
        .unwrap_err();
    assert_eq!(
        (thrown.class.as_str(), thrown.message),
        ("Exception", BEFORE_START.into())
    );
}

#[rstest]
fn testSetErrorsHandlerLevel(setup: Setup) {
    setup
        .handler
        .set_errors_handler_level(E_ALL ^ E_USER_NOTICE)
        .unwrap();
    setup.handler.start().unwrap();
    error_handler::trigger_error("hehe", E_USER_NOTICE).unwrap();
    assert_eq!(setup.connector.messages().len(), 0);
}

/// `checkFatalErrorOnShutDown()` (no upstream test, as it ends a script):
/// the last error goes to the client, and not to the old handler.
#[rstest]
fn the_last_error_is_sent_at_the_end(setup: Setup) {
    set_error_handler(Some(ErrorsHandler::new(|_| panic!("not called"))), E_ALL);
    setup.handler.start().unwrap();
    setup.handler.check_fatal_error_on_shut_down().unwrap();
    assert_eq!(setup.errors().len(), 0);

    set_error_handler(None, E_ALL);
    silence(|| error_handler::warning("no such file")).unwrap();
    setup.handler.check_fatal_error_on_shut_down().unwrap();
    assert_eq!(
        (setup.errors()[0].class.as_str(), &setup.errors()[0].data),
        ("E_WARNING", &"no such file".into())
    );
}

/// PHP gives an exception that nothing catches to the current handler (no
/// upstream test).
#[rstest]
fn an_uncaught_exception_goes_to_the_current_handler(setup: Setup) {
    assert!(!uncaught_exception(&new_exception()).unwrap());
    setup.handler.start().unwrap();
    assert!(uncaught_exception(&new_exception()).unwrap());
    assert_eq!(setup.errors().len(), 1);
    restore_exception_handler();
    assert!(!uncaught_exception(&new_exception()).unwrap());
}
