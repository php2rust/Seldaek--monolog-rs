//! SlackWebhookHandlerTest.php at monolog/monolog e371dd28.
//!
//! PHPUnit's `assertEquals()` ignores the order of string keys; the
//! expected arrays here are in the order `getSlackData()` builds them.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/SlackWebhookHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::formatter::LineFormatter;
use php2rs_seldaek_monolog::handler::slack::SlackRecord;
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, SlackOptions, SlackWebhookHandler, SocketHandlerOptions,
};
use php2rs_seldaek_monolog::{Level, LevelSpec, SharedFormatter};

use super::curl_support::RecordingClient;
use crate::support::{array, record};

/// `WEBHOOK_URL`.
const WEBHOOK_URL: &str =
    "https://hooks.slack.com/services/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E";

fn handler(channel: Option<&str>, options: SlackOptions) -> SlackWebhookHandler {
    SlackWebhookHandler::with_client(
        WEBHOOK_URL,
        channel,
        options,
        Arc::new(RecordingClient::answering("ok")),
    )
    .unwrap()
}

fn list(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

/// The constructor's `Level::Debug, false`.
fn debug_no_bubble() -> SocketHandlerOptions {
    SocketHandlerOptions {
        level: LevelSpec::Level(Level::Debug),
        bubble: false,
        ..SocketHandlerOptions::default()
    }
}

/// The level field of a long attachment.
fn level_field() -> Value {
    list(vec![Value::Array(array([
        ("title", "Level".into()),
        ("value", "WARNING".into()),
        ("short", false.into()),
    ]))])
}

#[test]
fn testConstructorMinimal() {
    let handler = handler(None, SlackOptions::default());
    let record = record();
    let slack_record = handler.get_slack_record();
    let attachment = array([
        ("fallback", "test".into()),
        ("text", "test".into()),
        ("color", SlackRecord::COLOR_WARNING.into()),
        ("fields", level_field()),
        ("mrkdwn_in", list(vec!["fields".into()])),
        ("ts", record.datetime.date().get_timestamp().into()),
        ("footer", Value::Null),
        ("footer_icon", Value::Null),
        ("title", "Message".into()),
    ]);
    assert_eq!(
        array([("attachments", list(vec![Value::Array(attachment)]))]),
        slack_record.get_slack_data(&record).unwrap()
    );
}

#[test]
fn testConstructorFull() {
    let handler = handler(
        Some("test-channel"),
        SlackOptions {
            username: Some("test-username".to_owned()),
            use_attachment: false,
            icon_emoji: Some(":ghost:".to_owned()),
            socket: debug_no_bubble(),
            ..SlackOptions::default()
        },
    );
    assert_eq!(
        array([
            ("username", "test-username".into()),
            ("channel", "test-channel".into()),
            ("text", "test".into()),
            ("icon_emoji", ":ghost:".into()),
        ]),
        handler
            .get_slack_record()
            .get_slack_data(&record())
            .unwrap()
    );
}

#[test]
fn testConstructorFullWithAttachment() {
    let handler = handler(
        Some("test-channel-with-attachment"),
        SlackOptions {
            username: Some("test-username-with-attachment".to_owned()),
            use_attachment: true,
            icon_emoji: Some("https://www.example.com/example.png".to_owned()),
            socket: debug_no_bubble(),
            ..SlackOptions::default()
        },
    );
    let record = record();
    let attachment = array([
        ("fallback", "test".into()),
        ("text", "test".into()),
        ("color", SlackRecord::COLOR_WARNING.into()),
        ("fields", level_field()),
        ("mrkdwn_in", list(vec!["fields".into()])),
        ("ts", record.datetime.date().get_timestamp().into()),
        ("footer", "test-username-with-attachment".into()),
        ("footer_icon", "https://www.example.com/example.png".into()),
        ("title", "Message".into()),
    ]);
    assert_eq!(
        array([
            ("username", "test-username-with-attachment".into()),
            ("channel", "test-channel-with-attachment".into()),
            ("attachments", list(vec![Value::Array(attachment)])),
            ("icon_url", "https://www.example.com/example.png".into()),
        ]),
        handler.get_slack_record().get_slack_data(&record).unwrap()
    );
}

#[test]
fn testGetFormatter() {
    let handler = handler(None, SlackOptions::default());
    let formatter = handler.get_formatter().unwrap();
    assert!(formatter.format(&record()).is_ok());
}

#[test]
fn testSetFormatter() {
    let handler = handler(None, SlackOptions::default());
    let formatter: SharedFormatter = Arc::new(LineFormatter::default());
    handler.set_formatter(formatter.clone()).unwrap();
    assert!(Arc::ptr_eq(&formatter, &handler.get_formatter().unwrap()));
}
