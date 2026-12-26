//! Dispatcher/DebugTest.php at php-console/php-console 3.1.8. The mocked
//! connector is a connector with an active client; the test reads the
//! messages it keeps. `debug_backtrace()` is a backtrace function that
//! gives PHPUnit's frames.
//!
//! Upstream: php-console/php-console test/Test/Dispatcher/DebugTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_php_console_php_console::dispatcher::{Debug, IgnoreTraceCalls};
use php2rs_php_console_php_console::{DebugMessage, Dumper, Message, SharedConnector, TraceCall};
use rstest::{fixture, rstest};

use crate::support::active_connector;

const FILE: &str = "/app/test/Test/Dispatcher/DebugTest.php";

struct Setup {
    connector: SharedConnector,
    dispatcher: Arc<Debug>,
}

/// `setUp()`.
#[fixture]
fn setup() -> Setup {
    let connector = active_connector();
    let dispatcher = Arc::new(Debug::new(
        connector.handle(),
        Arc::new(Mutex::new(Dumper::default())),
    ));
    Setup {
        connector,
        dispatcher,
    }
}

fn frame(pairs: &[(&str, Value)]) -> PhpArray {
    let mut frame = PhpArray::new();
    for (key, value) in pairs {
        frame.insert(*key, value.clone());
    }
    frame
}

/// The debug messages the connector got.
fn debug_messages(connector: &SharedConnector) -> Vec<DebugMessage> {
    connector
        .messages()
        .into_iter()
        .filter_map(|message| match message {
            Message::Debug(message) => Some(message),
            Message::Error(_) => None,
        })
        .collect()
}

#[rstest]
fn testDispatchMessageIsSent(setup: Setup) {
    setup
        .dispatcher
        .dispatch_debug(&Value::Int(123), &Value::Null, &IgnoreTraceCalls::default());
    assert_eq!(setup.connector.messages().len(), 1);
}

#[rstest]
fn testDispatchIgnoredOnNotActiveClient(setup: Setup) {
    setup.connector.disable();
    setup
        .dispatcher
        .dispatch_debug(&Value::Int(123), &Value::Null, &IgnoreTraceCalls::default());
    assert_eq!(setup.connector.messages().len(), 0);
}

#[rstest]
fn testDispatchDebugTagsAndData(setup: Setup) {
    setup.dispatcher.dispatch_debug(
        &Value::Int(123),
        &"t.a.g.s".into(),
        &IgnoreTraceCalls::default(),
    );
    let message = &debug_messages(&setup.connector)[0];
    assert_eq!(
        (message.data.clone(), message.tags.clone()),
        (
            Value::Int(123),
            Some(vec!["t".into(), "a".into(), "g".into(), "s".into()])
        )
    );
}

#[rstest]
fn testDispatchDataIsDumped(setup: Setup) {
    setup
        .dispatcher
        .set_dumper(Arc::new(Mutex::new(Dumper::new(1, 1, 9, 500_000))));
    setup.dispatcher.dispatch_debug(
        &"1234567890".into(),
        &Value::Null,
        &IgnoreTraceCalls::default(),
    );
    assert_eq!(
        debug_messages(&setup.connector),
        vec![DebugMessage {
            data: "123456...".into(),
            ..DebugMessage::default()
        }]
    );
}

#[rstest]
fn testTraceAndSourceDetectionDisabledByDefault(setup: Setup) {
    setup
        .dispatcher
        .dispatch_debug(&Value::Int(123), &Value::Null, &IgnoreTraceCalls::default());
    assert_eq!(debug_messages(&setup.connector)[0].trace, None);
}

#[rstest]
fn testSourceAndTraceDetection(setup: Setup) {
    // debug_backtrace() in the closure: the dispatchDebug() call, the
    // closure call, and the test method call.
    let last_call_line = 104;
    setup.dispatcher.set_backtrace(Box::new(move || {
        vec![
            frame(&[
                ("file", FILE.into()),
                ("line", Value::Int(101)),
                ("function", "dispatchDebug".into()),
                ("class", "PhpConsole\\Dispatcher\\Debug".into()),
                ("type", "->".into()),
            ]),
            frame(&[
                ("file", FILE.into()),
                ("line", Value::Int(last_call_line)),
                ("function", "PhpConsole\\Test\\Dispatcher\\{closure}".into()),
                ("class", "PhpConsole\\Test\\Dispatcher\\DebugTest".into()),
                ("type", "->".into()),
                (
                    "args",
                    Value::Array(PhpArray::list([
                        Value::Int(last_call_line),
                        Value::Null,
                        Value::Bool(true),
                        "0123456789012345".into(),
                        Value::Array(PhpArray::list([Value::Int(1), Value::Int(2)])),
                        Value::new_object(GenericObject::new("stdClass", PhpArray::new())),
                    ])),
                ),
            ]),
        ]
    }));
    setup.dispatcher.set_detect_trace_and_source(true);
    let mut data = PhpArray::new();
    data.insert("line", Value::Int(101));
    setup.dispatcher.dispatch_debug(
        &Value::Array(data),
        &Value::Null,
        &IgnoreTraceCalls::default(),
    );
    let message = &debug_messages(&setup.connector)[0];
    let actual_call = message
        .trace
        .as_ref()
        .and_then(|trace| trace.last())
        .cloned();
    assert_eq!(
        (message.file.as_deref(), message.line, actual_call),
        (
            Some(FILE),
            Some(101),
            Some(TraceCall {
                file: Some(FILE.to_owned()),
                line: Some(last_call_line),
                call: "PhpConsole\\Test\\Dispatcher\\DebugTest->{closure}(104, NULL, true, '01234567890123...', Array[2], stdClass)".to_owned(),
            })
        )
    );
}

/// `debug_backtrace()` in `dispatchDebug()` for a test method that sees
/// `count` calls: the `dispatchDebug()` call, the test method, its
/// `ReflectionMethod::invoke()`, and PHPUnit's calls.
fn phpunit_backtrace(count: i64) -> Vec<PhpArray> {
    (0..=count)
        .map(|i| {
            let class = match i {
                0 => "PhpConsole\\Dispatcher\\Debug",
                1 => "PhpConsole\\Test\\Dispatcher\\DebugTest",
                2 => "ReflectionMethod",
                _ => "PHPUnit_Framework_TestCase",
            };
            frame(&[
                ("file", format!("/app/vendor/phpunit/{i}.php").into()),
                ("line", Value::Int(i + 1)),
                ("function", "run".into()),
                ("class", class.into()),
                ("type", "->".into()),
            ])
        })
        .collect()
}

#[rstest]
fn testIgnoreCallsByNumber(setup: Setup) {
    let actual_trace_calls = 8;
    let ignore_trace_calls = 3;
    setup
        .dispatcher
        .set_backtrace(Box::new(move || phpunit_backtrace(actual_trace_calls)));
    setup.dispatcher.set_detect_trace_and_source(true);
    setup.dispatcher.dispatch_debug(
        &Value::Null,
        &Value::Null,
        &IgnoreTraceCalls::Number(ignore_trace_calls),
    );
    let trace = debug_messages(&setup.connector)[0].trace.clone().unwrap();
    assert_eq!(
        php_console_len(&trace),
        actual_trace_calls - ignore_trace_calls
    );
}

#[rstest]
fn testIgnoreCallsByClassNames(setup: Setup) {
    let actual_trace_calls = 8;
    let ignore_trace_classes = vec!["PhpConsole\\Test".to_owned(), "ReflectionMethod".to_owned()];
    setup
        .dispatcher
        .set_backtrace(Box::new(move || phpunit_backtrace(actual_trace_calls)));
    setup.dispatcher.set_detect_trace_and_source(true);
    setup.dispatcher.dispatch_debug(
        &Value::Null,
        &Value::Null,
        &IgnoreTraceCalls::ClassPrefixes(ignore_trace_classes),
    );
    let trace = debug_messages(&setup.connector)[0].trace.clone().unwrap();
    assert_eq!(php_console_len(&trace), actual_trace_calls - 2);
}

fn php_console_len(trace: &[TraceCall]) -> i64 {
    i64::try_from(trace.len()).unwrap()
}
