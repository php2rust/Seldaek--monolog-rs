//! LogmaticHandlerTest.php at monolog/monolog e371dd28.
//!
//! PHPUnit mocks `fsockopen()` and `streamSetTimeout()` and sets the
//! connection string by reflection; here a [`MockTransport`] gives the
//! memory stream.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/LogmaticHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{HandlerInterface, LogmaticHandler, SocketHandlerOptions};

use super::socket_support::MockTransport;
use crate::support::{get_record, record};

/// `createHandler()`.
fn create_handler(transport: &MockTransport) -> LogmaticHandler {
    LogmaticHandler::with_transport(
        "testToken",
        "testHostname",
        "testAppname",
        true,
        SocketHandlerOptions::default(),
        Arc::new(transport.clone()),
    )
    .unwrap()
}

fn matches(pattern: &[u8], content: &[u8]) -> bool {
    Pcre::new(pattern).unwrap().is_match(content).unwrap()
}

#[test]
fn testWriteContent() {
    let transport = MockTransport::default();
    let handler = create_handler(&transport);
    handler
        .handle(get_record(Level::Critical, "Critical write test"))
        .unwrap();
    assert!(matches(
        br#"/testToken {"message":"Critical write test","context":{},"level":500,"level_name":"CRITICAL","channel":"test","datetime":"(.*)","extra":{},"hostname":"testHostname","appname":"testAppname","@marker":\["sourcecode","php"\]}/"#,
        &transport.memory.read_1024()
    ));
}

#[test]
fn testWriteBatchContent() {
    let transport = MockTransport::default();
    let handler = create_handler(&transport);
    handler
        .handle_batch(vec![record(), record(), record()])
        .unwrap();
    assert!(matches(
        br#"/testToken {"message":"test","context":{},"level":300,"level_name":"WARNING","channel":"test","datetime":"(.*)","extra":{},"hostname":"testHostname","appname":"testAppname","@marker":\["sourcecode","php"\]}/"#,
        &transport.memory.read_1024()
    ));
}
