//! HelperTest.php at php-console/php-console 3.1.8. PHP runs each test in
//! a new process state for the static registration; here the registration
//! belongs to a thread, and each test unregisters first. The mocked debug dispatcher is the connector's
//! own; the test reads the messages it keeps.
//!
//! Upstream: php-console/php-console test/Test/HelperTest.php

use std::sync::Arc;
use std::thread;

use php2rs_compatibility_tools::value::Value;
use php2rs_php_console_php_console::dispatcher::IgnoreTraceCalls;
use php2rs_php_console_php_console::{
    Connector, DebugMessage, Handler, Helper, Message, SharedConnector,
};
use rstest::{fixture, rstest};

use crate::support::active_connector;

struct Setup {
    connector: SharedConnector,
}

impl Drop for Setup {
    fn drop(&mut self) {
        Helper::unregister();
    }
}

/// No registration, for the tests that need no connector.
#[fixture]
fn unregistered() {
    Helper::unregister();
}

/// `setUp()`: an active connector.
#[fixture]
fn setup() -> Setup {
    Helper::unregister();
    Setup {
        connector: active_connector(),
    }
}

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
fn testCallNotRegisteredDebugNotDispatcher(setup: Setup) {
    Helper::debug(&Value::Int(123), &Value::Null, &IgnoreTraceCalls::default());
    assert_eq!(setup.connector.messages().len(), 0);
}

#[rstest]
fn testGetConnectorBeforeRegisterThrowsException(#[from(unregistered)] (): ()) {
    assert_eq!(Helper::get_connector().unwrap_err().class, "Exception");
}

#[rstest]
fn testGetHandlerBeforeRegisterThrowsException(#[from(unregistered)] (): ()) {
    assert_eq!(Helper::get_handler().unwrap_err().class, "Exception");
}

#[rstest]
fn testDoubleRegisterThrowsException(#[from(unregistered)] (): ()) {
    Helper::register(None, None).unwrap();
    assert_eq!(Helper::register(None, None).unwrap_err().class, "Exception");
}

#[rstest]
fn testGetDefaultConnector(#[from(unregistered)] (): ()) {
    let connector = Helper::register(None, None).unwrap();
    assert!(Arc::ptr_eq(&connector, &Connector::get_instance().unwrap()));
}

#[rstest]
fn testIsRegisteredReturnsFalse(#[from(unregistered)] (): ()) {
    assert!(!Helper::is_registered());
}

#[rstest]
fn testIsRegisteredReturnsTrue(#[from(unregistered)] (): ()) {
    Helper::register(None, None).unwrap();
    assert!(Helper::is_registered());
}

#[rstest]
fn testGetCustomConnector(setup: Setup) {
    Helper::register(Some(setup.connector.clone()), None).unwrap();
    assert!(Arc::ptr_eq(
        &setup.connector,
        &Helper::get_connector().unwrap()
    ));
}

#[rstest]
fn testGetDefaultHandler(#[from(unregistered)] (): ()) {
    Helper::register(None, None).unwrap();
    let handler = Helper::get_handler().unwrap();
    assert!(handler.same(&Handler::get_instance().unwrap()));
}

#[rstest]
fn testGetCustomHandler(setup: Setup) {
    let handler = Handler::new(setup.connector.clone());
    Helper::register(Some(setup.connector.clone()), Some(handler.clone())).unwrap();
    assert!(handler.same(&Helper::get_handler().unwrap()));
}

#[rstest]
fn testDebug(setup: Setup) {
    Helper::register(Some(setup.connector.clone()), None).unwrap();
    Helper::debug(&Value::Int(123), &"db".into(), &IgnoreTraceCalls::default());
    let message = &debug_messages(&setup.connector)[0];
    assert_eq!(
        (message.data.clone(), message.tags.clone()),
        (Value::Int(123), Some(vec!["db".to_owned()]))
    );
}

#[rstest]
fn testCallStaticDebug(setup: Setup) {
    Helper::register(Some(setup.connector.clone()), None).unwrap();
    Helper::call("db", &[Value::Int(123)]);
    let message = &debug_messages(&setup.connector)[0];
    assert_eq!(
        (message.data.clone(), message.tags.clone()),
        (Value::Int(123), Some(vec!["db".to_owned()]))
    );
}

/// A PHP static lives for one request (no upstream test): the connector of
/// one visitor is not the one of another.
#[rstest]
fn another_request_registers_its_own_connector(setup: Setup) {
    Helper::register(Some(setup.connector.clone()), None).unwrap();
    let other = thread::spawn(|| Helper::register(None, None).unwrap())
        .join()
        .unwrap();
    assert!(!Arc::ptr_eq(&setup.connector, &other));
}
