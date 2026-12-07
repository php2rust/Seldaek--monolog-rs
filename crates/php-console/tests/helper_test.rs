//! HelperTest.php at php-console/php-console 3.1.8. PHP runs each test in
//! a new process state for the static registration; here the tests take
//! a lock and unregister. The mocked debug dispatcher is the connector's
//! own; the test reads the messages it keeps.
//!
//! Upstream: php-console/php-console test/Test/HelperTest.php

#![expect(
    clippy::used_underscore_binding,
    reason = "the fixture's lock guard is held for the test, not read"
)]

use std::sync::{Arc, Mutex, MutexGuard};

use php_console::dispatcher::IgnoreTraceCalls;
use php_console::{Connector, DebugMessage, Helper, Message, SharedConnector};
use php_value::Value;
use rstest::{fixture, rstest};

use crate::support::active_connector;

/// The tests share the static registration.
static HELPER: Mutex<()> = Mutex::new(());

struct Setup {
    _guard: MutexGuard<'static, ()>,
    connector: SharedConnector,
}

impl Drop for Setup {
    fn drop(&mut self) {
        Helper::unregister();
    }
}

/// The lock alone, for the tests that need no connector.
#[fixture]
fn serial() -> MutexGuard<'static, ()> {
    let guard = HELPER.lock().unwrap();
    Helper::unregister();
    guard
}

/// `setUp()`: an active connector.
#[fixture]
fn setup() -> Setup {
    let guard = HELPER.lock().unwrap();
    Helper::unregister();
    Setup {
        _guard: guard,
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
fn testGetConnectorBeforeRegisterThrowsException(#[from(serial)] _serial: MutexGuard<'static, ()>) {
    assert_eq!(Helper::get_connector().unwrap_err().class, "Exception");
}

#[rstest]
fn testDoubleRegisterThrowsException(#[from(serial)] _serial: MutexGuard<'static, ()>) {
    Helper::register(None).unwrap();
    assert_eq!(Helper::register(None).unwrap_err().class, "Exception");
}

#[rstest]
fn testGetDefaultConnector(#[from(serial)] _serial: MutexGuard<'static, ()>) {
    let connector = Helper::register(None).unwrap();
    assert!(Arc::ptr_eq(&connector, &Connector::get_instance().unwrap()));
}

#[rstest]
fn testIsRegisteredReturnsFalse(#[from(serial)] _serial: MutexGuard<'static, ()>) {
    assert!(!Helper::is_registered());
}

#[rstest]
fn testIsRegisteredReturnsTrue(#[from(serial)] _serial: MutexGuard<'static, ()>) {
    Helper::register(None).unwrap();
    assert!(Helper::is_registered());
}

#[rstest]
fn testGetCustomConnector(setup: Setup) {
    Helper::register(Some(setup.connector.clone())).unwrap();
    assert!(Arc::ptr_eq(
        &setup.connector,
        &Helper::get_connector().unwrap()
    ));
}

#[rstest]
fn testDebug(setup: Setup) {
    Helper::register(Some(setup.connector.clone())).unwrap();
    Helper::debug(&Value::Int(123), &"db".into(), &IgnoreTraceCalls::default());
    let message = &debug_messages(&setup.connector)[0];
    assert_eq!(
        (message.data.clone(), message.tags.clone()),
        (Value::Int(123), Some(vec!["db".to_owned()]))
    );
}

#[rstest]
fn testCallStaticDebug(setup: Setup) {
    Helper::register(Some(setup.connector.clone())).unwrap();
    Helper::call("db", &[Value::Int(123)]);
    let message = &debug_messages(&setup.connector)[0];
    assert_eq!(
        (message.data.clone(), message.tags.clone()),
        (Value::Int(123), Some(vec!["db".to_owned()]))
    );
}
