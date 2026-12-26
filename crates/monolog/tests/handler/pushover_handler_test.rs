//! PushoverHandlerTest.php at monolog/monolog e371dd28.
//!
//! PHPUnit mocks `fsockopen()`, `streamSetTimeout()` and `closeSocket()`
//! and sets the connection string by reflection; here a
//! [`MockTransport`] gives the memory stream. `testWriteContent`
//! depends on the content of `testWriteHeader`; here both write it.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/PushoverHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, PushoverHandler, PushoverOptions,
};

use super::socket_support::MockTransport;
use crate::support::{IdentityFormatter, get_record, record_with};

/// `createHandler($token, $user, $title)`.
fn create_handler(
    transport: &MockTransport,
    token: &str,
    users: &[&str],
    title: &str,
) -> PushoverHandler {
    let handler = PushoverHandler::with_transport(
        token,
        users,
        PushoverOptions {
            title: Some(title.to_owned()),
            ..PushoverOptions::default()
        },
        Arc::new(transport.clone()),
    )
    .unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler
}

/// `createHandler()` with its defaults.
fn default_handler(transport: &MockTransport) -> PushoverHandler {
    create_handler(transport, "myToken", &["myUser"], "Monolog")
}

fn matches(pattern: &[u8], content: &[u8]) -> bool {
    Pcre::new(pattern).unwrap().is_match(content).unwrap()
}

/// The content of a handler with no priority notifications.
fn write_without_priority(message: &str) -> Vec<u8> {
    let transport = MockTransport::default();
    let handler = default_handler(&transport);
    // skip priority notifications
    handler.set_high_priority_level(Level::Emergency).unwrap();
    handler
        .handle(record_with(Level::Critical, message))
        .unwrap();
    transport.memory.read_1024()
}

/// The content of a default handler.
fn write_default(level: Level) -> Vec<u8> {
    let transport = MockTransport::default();
    let handler = default_handler(&transport);
    handler.handle(get_record(level, "test1")).unwrap();
    transport.memory.read_1024()
}

#[test]
fn testWriteHeader() {
    assert!(matches(
        br"/POST \/1\/messages.json HTTP\/1.1\r\nHost: api.pushover.net\r\nContent-Type: application\/x-www-form-urlencoded\r\nContent-Length: \d{2,4}\r\n\r\n/",
        &write_without_priority("test1")
    ));
}

#[test]
fn testWriteContent() {
    assert!(matches(
        br"/token=myToken&user=myUser&message=test1&title=Monolog&timestamp=\d{10}$/",
        &write_without_priority("test1")
    ));
}

#[test]
fn testWriteWithComplexTitle() {
    let transport = MockTransport::default();
    let handler = create_handler(&transport, "myToken", &["myUser"], "Backup finished - SQL1");
    handler
        .handle(get_record(Level::Critical, "test1"))
        .unwrap();
    assert!(matches(
        br"/title=Backup\+finished\+-\+SQL1/",
        &transport.memory.read_1024()
    ));
}

#[test]
fn testWriteWithComplexMessage() {
    assert!(matches(
        br"/message=Backup\+of\+database\+%22example%22\+finished\+in\+16\+minutes\./",
        &write_without_priority(r#"Backup of database "example" finished in 16 minutes."#)
    ));
}

#[test]
fn testWriteWithTooLongMessage() {
    let message = format!("test{}", "a".repeat(516));
    let expected_message = &message[..505];
    let pattern = format!("/message={expected_message}&title/");
    assert!(matches(
        pattern.as_bytes(),
        &write_without_priority(&message)
    ));
}

#[test]
fn testWriteWithHighPriority() {
    assert!(matches(
        br"/token=myToken&user=myUser&message=test1&title=Monolog&timestamp=\d{10}&priority=1$/",
        &write_default(Level::Critical)
    ));
}

#[test]
fn testWriteWithEmergencyPriority() {
    assert!(matches(
        br"/token=myToken&user=myUser&message=test1&title=Monolog&timestamp=\d{10}&priority=2&retry=30&expire=25200$/",
        &write_default(Level::Emergency)
    ));
}

#[test]
fn testWriteToMultipleUsers() {
    let transport = MockTransport::default();
    let handler = create_handler(&transport, "myToken", &["userA", "userB"], "Monolog");
    handler
        .handle(get_record(Level::Emergency, "test1"))
        .unwrap();
    let content = transport.memory.read_1024();
    assert_eq!(
        (true, true),
        (
            matches(
                br"/token=myToken&user=userA&message=test1&title=Monolog&timestamp=\d{10}&priority=2&retry=30&expire=25200POST/",
                &content
            ),
            matches(
                br"/token=myToken&user=userB&message=test1&title=Monolog&timestamp=\d{10}&priority=2&retry=30&expire=25200$/",
                &content
            )
        )
    );
}
