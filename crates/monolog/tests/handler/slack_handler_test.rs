//! SlackHandlerTest.php at monolog/monolog e371dd28.
//!
//! PHPUnit mocks `fsockopen()`, `streamSetTimeout()` and `closeSocket()`
//! and sets the connection string by reflection; here a
//! [`MockTransport`] gives the memory stream.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/SlackHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::url;
use php2rs_seldaek_monolog::formatter::LineFormatter;
use php2rs_seldaek_monolog::handler::slack::SlackRecord;
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, SlackHandler, SlackOptions, SocketHandlerOptions,
};
use php2rs_seldaek_monolog::{Level, LevelSpec};
use rstest::rstest;

use super::socket_support::MockTransport;
use crate::support::{IdentityFormatter, get_record};

/// `createHandler($token, $channel, $username, $useAttachment,
/// $iconEmoji)`, then one record written; the content of the stream.
fn write(
    use_attachment: bool,
    icon_emoji: Option<&str>,
    level: Level,
    message: &'static str,
) -> Vec<u8> {
    let transport = MockTransport::default();
    let handler = create_handler(&transport, use_attachment, icon_emoji);
    handler.handle(get_record(level, message)).unwrap();
    transport.memory.read_1024()
}

fn create_handler(
    transport: &MockTransport,
    use_attachment: bool,
    icon_emoji: Option<&str>,
) -> SlackHandler {
    let handler = SlackHandler::with_transport(
        "myToken",
        "channel1",
        SlackOptions {
            username: Some("Monolog".to_owned()),
            use_attachment,
            icon_emoji: icon_emoji.map(str::to_owned),
            socket: SocketHandlerOptions {
                level: LevelSpec::Level(Level::Debug),
                ..SocketHandlerOptions::default()
            },
            ..SlackOptions::default()
        },
        Arc::new(transport.clone()),
    )
    .unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler
}

fn matches(pattern: &[u8], content: &[u8]) -> bool {
    Pcre::new(pattern).unwrap().is_match(content).unwrap()
}

#[test]
fn testWriteHeader() {
    assert!(matches(
        br"{POST /api/chat.postMessage HTTP/1.1\r\nHost: slack.com\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: \d{2,4}\r\n\r\n}",
        &write(true, None, Level::Critical, "test1")
    ));
}

#[test]
fn testWriteContent() {
    let content = write(true, None, Level::Critical, "test1");
    assert_eq!(
        (true, true, true, true),
        (
            matches(b"/username=Monolog/", &content),
            matches(b"/channel=channel1/", &content),
            matches(b"/token=myToken/", &content),
            matches(b"/attachments/", &content)
        )
    );
}

#[test]
fn testWriteContentUsesFormatterIfProvided() {
    let content = write(false, None, Level::Critical, "test1");
    let transport = MockTransport::default();
    let handler = create_handler(&transport, false, None);
    handler
        .set_formatter(Arc::new(LineFormatter::new(Some("foo--%message%"), None)))
        .unwrap();
    handler
        .handle(get_record(Level::Critical, "test2"))
        .unwrap();
    let content2 = transport.memory.read_1024();
    assert_eq!(
        (true, true),
        (
            matches(b"/text=test1/", &content),
            matches(b"/text=foo--test2/", &content2)
        )
    );
}

#[test]
fn testWriteContentWithEmoji() {
    assert!(matches(
        b"/icon_emoji=%3Aalien%3A/",
        &write(true, Some("alien"), Level::Critical, "test1")
    ));
}

#[rstest]
#[case::debug(Level::Debug, String::from_utf8(url::urlencode(SlackRecord::COLOR_DEFAULT.as_bytes())).unwrap())]
#[case::info(Level::Info, SlackRecord::COLOR_GOOD.to_owned())]
#[case::notice(Level::Notice, SlackRecord::COLOR_GOOD.to_owned())]
#[case::warning(Level::Warning, SlackRecord::COLOR_WARNING.to_owned())]
#[case::error(Level::Error, SlackRecord::COLOR_DANGER.to_owned())]
#[case::critical(Level::Critical, SlackRecord::COLOR_DANGER.to_owned())]
#[case::alert(Level::Alert, SlackRecord::COLOR_DANGER.to_owned())]
#[case::emergency(Level::Emergency, SlackRecord::COLOR_DANGER.to_owned())]
fn testWriteContentWithColors(#[case] level: Level, #[case] expected_color: String) {
    let pattern = format!("/%22color%22%3A%22{expected_color}/");
    assert!(matches(
        pattern.as_bytes(),
        &write(true, None, level, "test1")
    ));
}

#[test]
fn testWriteContentWithPlainTextMessage() {
    assert!(matches(
        b"/text=test1/",
        &write(false, None, Level::Critical, "test1")
    ));
}
