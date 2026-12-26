//! FlowdockHandlerTest.php at monolog/monolog e371dd28.
//!
//! PHPUnit mocks `fsockopen()`, `streamSetTimeout()` and `closeSocket()`
//! and sets the connection string by reflection; here a
//! [`MockTransport`] gives the memory stream, which keeps what was
//! written after the socket closes. `testWriteContent` depends on the
//! content of `testWriteHeader`; here both write it.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/FlowdockHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::formatter::FlowdockFormatter;
use php2rs_seldaek_monolog::handler::{
    FlowdockHandler, FormattableHandlerInterface, HandlerInterface, SocketHandlerOptions,
};

use super::socket_support::MockTransport;
use crate::support::get_record;

/// `createHandler($token)`.
fn create_handler(transport: &MockTransport, token: &str) -> FlowdockHandler {
    let handler = FlowdockHandler::with_transport(
        token,
        SocketHandlerOptions::default(),
        Arc::new(transport.clone()),
    )
    .unwrap();
    handler
        .set_formatter(Arc::new(FlowdockFormatter::new(
            "test_source",
            "source@test.com",
        )))
        .unwrap();
    handler
}

fn matches(pattern: &[u8], content: &[u8]) -> bool {
    Pcre::new(pattern).unwrap().is_match(content).unwrap()
}

/// `testWriteHeader()`'s content.
fn write_header() -> Vec<u8> {
    let transport = MockTransport::default();
    let handler = create_handler(&transport, "myToken");
    handler
        .handle(get_record(Level::Critical, "test1"))
        .unwrap();
    transport.memory.read_1024()
}

#[test]
fn testWriteHeader() {
    assert!(matches(
        br"/POST \/v1\/messages\/team_inbox\/.* HTTP\/1.1\r\nHost: api.flowdock.com\r\nContent-Type: application\/json\r\nContent-Length: \d{2,4}\r\n\r\n/",
        &write_header()
    ));
}

#[test]
fn testWriteContent() {
    let content = write_header();
    assert_eq!(
        (true, true),
        (
            matches(br#"/"source":"test_source"/"#, &content),
            matches(br#"/"from_address":"source@test\.com"/"#, &content)
        )
    );
}
