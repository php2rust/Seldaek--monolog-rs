//! Dispatcher/ErrorsTest.php at php-console/php-console 3.1.8. The
//! mocked connector is a connector with an active client; the test reads
//! the messages it keeps. Exceptions are exception objects with PHP's
//! methods, thrown in this file.
//!
//! Upstream: php-console/php-console test/Test/Dispatcher/ErrorsTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rs_php_console_php_console::dispatcher::{Errors, IgnoreTraceCalls};
use php2rs_php_console_php_console::{Dumper, ErrorMessage, Message, SharedConnector};
use rstest::{fixture, rstest};

use crate::support::active_connector;

const FILE: &str = "/app/test/Test/Dispatcher/ErrorsTest.php";
/// `E_WARNING`.
const E_WARNING: i64 = 2;
/// `E_NOTICE`.
const E_NOTICE: i64 = 8;

struct Setup {
    connector: SharedConnector,
    dispatcher: Arc<Errors>,
}

/// `setUp()`.
#[fixture]
fn setup() -> Setup {
    let connector = active_connector();
    let dispatcher = Arc::new(Errors::new(
        connector.handle(),
        Arc::new(Mutex::new(Dumper::default())),
    ));
    Setup {
        connector,
        dispatcher,
    }
}

/// An exception: class, message, code, line and previous exception, with
/// the test method in its trace.
#[derive(Debug, Clone)]
struct TestException {
    class: &'static str,
    message: Value,
    code: i64,
    line: i64,
    previous: Option<Box<Self>>,
}

impl TestException {
    fn new(class: &'static str, message: impl Into<Value>, code: i64, line: i64) -> Self {
        Self {
            class,
            message: message.into(),
            code,
            line,
            previous: None,
        }
    }

    fn with_previous(mut self, previous: Self) -> Self {
        self.previous = Some(Box::new(previous));
        self
    }

    fn object(self) -> Value {
        Value::new_object(self)
    }
}

impl PhpObject for TestException {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name {
            "getMessage" => self.message.clone(),
            "getCode" => Value::Int(self.code),
            "getFile" => FILE.into(),
            "getLine" => Value::Int(self.line),
            "getTrace" => Value::Array(PhpArray::list([Value::Array(test_method_frame())])),
            "getPrevious" => self
                .previous
                .as_deref()
                .map_or(Value::Null, |previous| previous.clone().object()),
            _ => return None,
        }))
    }
}

/// The test method's call, by PHPUnit.
fn test_method_frame() -> PhpArray {
    let mut frame = PhpArray::new();
    frame.insert("file", "/app/vendor/phpunit/TestCase.php".into());
    frame.insert("line", Value::Int(10));
    frame.insert("function", "testDispatch".into());
    frame.insert("class", "PhpConsole\\Test\\Dispatcher\\ErrorsTest".into());
    frame.insert("type", "->".into());
    frame
}

fn error_messages(connector: &SharedConnector) -> Vec<ErrorMessage> {
    connector
        .messages()
        .into_iter()
        .filter_map(|message| match message {
            Message::Error(message) => Some(message),
            Message::Debug(_) => None,
        })
        .collect()
}

/// The fields `assertContainsRecursive()` checks.
fn summary(message: &ErrorMessage) -> (Value, String, Value, Option<String>, Option<i64>) {
    (
        message.code.clone(),
        message.class.clone(),
        message.data.clone(),
        message.file.clone(),
        message.line,
    )
}

fn no_trace() -> IgnoreTraceCalls {
    IgnoreTraceCalls::default()
}

#[rstest]
fn testDispatchErrorMessageData(setup: Setup) {
    setup.dispatcher.dispatch_error(
        &Value::Int(E_WARNING),
        &"error_text".into(),
        Some(FILE),
        Some(100),
        &no_trace(),
    );
    let messages = error_messages(&setup.connector);
    assert_eq!(
        summary(&messages[0]),
        (
            Value::Int(E_WARNING),
            "E_WARNING".to_owned(),
            Value::from("error_text"),
            Some(FILE.to_owned()),
            Some(100)
        )
    );
}

#[rstest]
fn testDispatchErrorMessageIsDumped(setup: Setup) {
    setup
        .dispatcher
        .set_dumper(Arc::new(Mutex::new(Dumper::new(1, 1, 9, 500_000))));
    setup.dispatcher.dispatch_error(
        &Value::Null,
        &Value::Int(1_234_567_890),
        None,
        None,
        &no_trace(),
    );
    assert_eq!(
        error_messages(&setup.connector)[0].data,
        Value::from("123456...")
    );
}

#[rstest]
fn testDispatchErrorActualTrace(setup: Setup) {
    setup.dispatcher.set_backtrace(Box::new(|| {
        let mut dispatch = PhpArray::new();
        dispatch.insert("file", FILE.into());
        dispatch.insert("line", Value::Int(70));
        dispatch.insert("function", "dispatchError".into());
        dispatch.insert("class", "PhpConsole\\Dispatcher\\Errors".into());
        dispatch.insert("type", "->".into());
        // PHPUnit calls the test method through reflection, so its frame
        // has no file and the next frame is the reflection call.
        let mut test_method = test_method_frame();
        test_method.remove(&"file".into());
        test_method.remove(&"line".into());
        test_method.insert("function", "testDispatchErrorActualTrace".into());
        let mut invoke = PhpArray::new();
        invoke.insert("file", "/app/vendor/phpunit/TestCase.php".into());
        invoke.insert("line", Value::Int(1100));
        invoke.insert("function", "invokeArgs".into());
        invoke.insert("class", "ReflectionMethod".into());
        invoke.insert("type", "->".into());
        vec![dispatch, test_method, invoke]
    }));
    setup
        .dispatcher
        .dispatch_error(&Value::Null, &Value::Null, None, None, &no_trace());
    let last_call = error_messages(&setup.connector)[0]
        .trace
        .as_ref()
        .and_then(|trace| trace.last())
        .map_or_else(String::new, |call| call.call.clone());
    assert_eq!(
        (
            last_call.contains("PhpConsole\\Test\\Dispatcher\\ErrorsTest"),
            last_call.contains("testDispatch")
        ),
        (true, true)
    );
}

#[rstest]
fn testDispatchExceptionMessageData(setup: Setup) {
    let exception = TestException::new("Exception", "exception_test", 100, 120);
    setup.dispatcher.dispatch_exception(&exception.object());
    assert_eq!(
        summary(&error_messages(&setup.connector)[0]),
        (
            Value::Int(100),
            "Exception".to_owned(),
            Value::from("exception_test"),
            Some(FILE.to_owned()),
            Some(120)
        )
    );
}

#[rstest]
fn testDispatchExceptionMessageIsDumped(setup: Setup) {
    setup
        .dispatcher
        .set_dumper(Arc::new(Mutex::new(Dumper::new(1, 1, 9, 500_000))));
    setup
        .dispatcher
        .dispatch_exception(&TestException::new("Exception", "1234567890", 0, 130).object());
    assert_eq!(
        error_messages(&setup.connector)[0].data,
        Value::from("123456...")
    );
}

#[rstest]
fn testDispatchExceptionActualTrace(setup: Setup) {
    setup
        .dispatcher
        .dispatch_exception(&TestException::new("Exception", "", 0, 140).object());
    let last_call = error_messages(&setup.connector)[0]
        .trace
        .as_ref()
        .and_then(|trace| trace.last())
        .map_or_else(String::new, |call| call.call.clone());
    assert_eq!(
        (
            last_call.contains("PhpConsole\\Test\\Dispatcher\\ErrorsTest"),
            last_call.contains("testDispatch")
        ),
        (true, true)
    );
}

#[rstest]
fn testDisableDispatchPreviousExceptions(setup: Setup) {
    setup.dispatcher.set_dispatch_previous_exceptions(false);
    let exception = TestException::new("Exception", Value::Null, 0, 150).with_previous(
        TestException::new("Exception", Value::Null, 0, 151).with_previous(TestException::new(
            "Exception",
            Value::Null,
            0,
            152,
        )),
    );
    setup.dispatcher.dispatch_exception(&exception.object());
    assert_eq!(setup.connector.messages().len(), 1);
}

#[rstest]
fn testDispatchErrorIgnoreRepeatedSource(setup: Setup) {
    for _ in 0..2 {
        setup.dispatcher.dispatch_error(
            &Value::Null,
            &Value::Null,
            Some(FILE),
            Some(100),
            &no_trace(),
        );
    }
    assert_eq!(setup.connector.messages().len(), 1);
}

#[rstest]
fn testDispatchErrorNotIgnoreRepeatedSourceDifferentClass(setup: Setup) {
    for code in [E_WARNING, E_NOTICE] {
        setup.dispatcher.dispatch_error(
            &Value::Int(code),
            &Value::Null,
            Some(FILE),
            Some(100),
            &no_trace(),
        );
    }
    assert_eq!(setup.connector.messages().len(), 2);
}

#[rstest]
fn testDispatchErrorWithDisabledIgnoreRepeatedSource(setup: Setup) {
    setup.dispatcher.set_ignore_repeated_source(false);
    for _ in 0..2 {
        setup.dispatcher.dispatch_error(
            &Value::Null,
            &Value::Null,
            Some(FILE),
            Some(100),
            &no_trace(),
        );
    }
    assert_eq!(setup.connector.messages().len(), 2);
}

#[rstest]
fn testDispatchExceptionIgnoreRepeatedSource(setup: Setup) {
    let exception = TestException::new("Exception", "", 0, 160).object();
    setup.dispatcher.dispatch_exception(&exception);
    setup.dispatcher.dispatch_exception(&exception);
    assert_eq!(setup.connector.messages().len(), 1);
}

#[rstest]
fn testDispatchExceptionNotIgnoreRepeatedSourceDifferentClass(setup: Setup) {
    // Both thrown on the same line, as in PHP's test.
    let exception2 = TestException::new(
        "PhpConsole\\Test\\Dispatcher_ErrorsDraftException",
        "",
        0,
        170,
    );
    let exception1 = TestException::new("Exception", "", 0, 170).with_previous(exception2.clone());
    setup.dispatcher.dispatch_exception(&exception1.object());
    setup.dispatcher.dispatch_exception(&exception2.object());
    assert_eq!(setup.connector.messages().len(), 2);
}

#[rstest]
fn testDispatchExceptionWithDisabledIgnoreRepeatedSource(setup: Setup) {
    setup.dispatcher.set_ignore_repeated_source(false);
    let exception = TestException::new("Exception", "", 0, 180).object();
    setup.dispatcher.dispatch_exception(&exception);
    setup.dispatcher.dispatch_exception(&exception);
    assert_eq!(setup.connector.messages().len(), 2);
}
