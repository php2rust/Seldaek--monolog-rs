//! ConnectorTest.php at php-console/php-console 3.1.8. The eval
//! dispatcher tests are `n/a`: Rust cannot run PHP code.
//!
//! Upstream: php-console/php-console test/Test/ConnectorTest.php

use std::sync::{Arc, Mutex};

use php2rs_php_console_php_console::dispatcher::{Debug, Errors};
use php2rs_php_console_php_console::{Connector, Dumper, SharedConnector};
use rstest::{fixture, rstest};

/// `setUp()`.
#[fixture]
fn connector() -> SharedConnector {
    Connector::get_instance().unwrap()
}

#[test]
fn testIsSingleton() {
    let first = Connector::get_instance().unwrap();
    let second = Connector::get_instance().unwrap();
    assert!(Arc::ptr_eq(&first, &second));
}

#[test]
fn testIsNotActiveClientByDefault() {
    assert!(!Connector::get_instance().unwrap().is_active_client());
}

#[test]
fn testIsNotAuthorizedByDefault() {
    assert!(!Connector::get_instance().unwrap().is_authorized());
}

#[rstest]
fn testGetDebugDispatcher(connector: SharedConnector) {
    let dispatcher = connector.get_debug_dispatcher();
    assert!(Arc::ptr_eq(&dispatcher, &connector.get_debug_dispatcher()));
}

#[rstest]
fn testSetDebugDispatcher(connector: SharedConnector) {
    let dispatcher = Arc::new(Debug::new(
        connector.handle(),
        Arc::new(Mutex::new(Dumper::default())),
    ));
    connector.set_debug_dispatcher(dispatcher.clone());
    assert!(Arc::ptr_eq(&dispatcher, &connector.get_debug_dispatcher()));
}

#[rstest]
fn testGetErrorsDispatcher(connector: SharedConnector) {
    let dispatcher = connector.get_errors_dispatcher();
    assert!(Arc::ptr_eq(&dispatcher, &connector.get_errors_dispatcher()));
}

#[rstest]
fn testSetErrorsDispatcher(connector: SharedConnector) {
    let dispatcher = Arc::new(Errors::new(
        connector.handle(),
        Arc::new(Mutex::new(Dumper::default())),
    ));
    connector.set_errors_dispatcher(dispatcher.clone());
    assert!(Arc::ptr_eq(&dispatcher, &connector.get_errors_dispatcher()));
}
