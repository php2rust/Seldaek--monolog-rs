//! TelegramBotHandlerTest.php at monolog/monolog e371dd28.
//!
//! PHPUnit mocks `send()`; here a recording curl client takes the
//! request. The tests that call the protected `validateApiResponse()`
//! and `handleMessageLength()` by reflection call them directly.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/TelegramBotHandlerTest.php

use std::sync::Arc;

use php2rs_seldaek_monolog::handler::{HandlerInterface, TelegramBotHandler, TelegramBotOptions};
use php2rs_seldaek_monolog::{Level, LevelSpec};
use rstest::rstest;

use super::curl_support::RecordingClient;
use crate::support::record;

fn handler(options: TelegramBotOptions) -> TelegramBotHandler {
    TelegramBotHandler::new("testKey", "testChannel", options).unwrap()
}

/// `substr_count($haystack, $needle)`.
fn count(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|w| *w == needle)
        .count()
}

/// Without `<code>` and `</code>`.
fn without_code(text: &[u8]) -> Vec<u8> {
    String::from_utf8_lossy(text)
        .replace("<code>", "")
        .replace("</code>", "")
        .into_bytes()
}

#[test]
fn testSendTelegramRequest() {
    let client = Arc::new(RecordingClient::answering(r#"{"ok":true}"#));
    let handler = TelegramBotHandler::with_client(
        "testKey",
        "testChannel",
        TelegramBotOptions {
            level: LevelSpec::Level(Level::Debug),
            parse_mode: Some("Markdown".to_owned()),
            disable_web_page_preview: Some(false),
            disable_notification: Some(true),
            split_long_messages: true,
            ..TelegramBotOptions::default()
        },
        client.clone(),
    )
    .unwrap();
    handler.handle(record()).unwrap();
    assert!(!client.requests.lock().unwrap().is_empty());
}

#[test]
fn testSetInvalidParseMode() {
    let thrown = handler(TelegramBotOptions::default())
        .set_parse_mode(Some("invalid parse mode"))
        .unwrap_err();
    assert_eq!("InvalidArgumentException", thrown.class);
}

#[test]
fn testSetParseMode() {
    assert!(
        handler(TelegramBotOptions::default())
            .set_parse_mode(Some("HTML"))
            .is_ok()
    );
}

#[rstest]
#[case::curl_returned_false(None, "No response")]
#[case::non_json_html_body(Some(&b"<html>502 Bad Gateway</html>"[..]), "Unexpected non-JSON response")]
#[case::empty_body(Some(&b""[..]), "Unexpected non-JSON response")]
#[case::ok_false_with_description(
    Some(&br#"{"ok":false,"description":"Bad Request: chat not found"}"#[..]),
    "Bad Request: chat not found"
)]
#[case::ok_false_without_description(Some(&br#"{"ok":false}"#[..]), "Unknown error")]
#[case::ok_key_missing_entirely(Some(&br#"{"error":"something else"}"#[..]), "Unknown error")]
fn testValidateApiResponseFailures(
    #[case] raw_result: Option<&[u8]>,
    #[case] expected_message: &str,
) {
    let thrown = TelegramBotHandler::validate_api_response(raw_result).unwrap_err();
    assert_eq!(
        ("RuntimeException", true),
        (
            thrown.class.as_str(),
            thrown.message.to_string().contains(expected_message)
        )
    );
}

#[test]
fn testValidateApiResponseAcceptsSuccess() {
    assert!(
        TelegramBotHandler::validate_api_response(Some(
            br#"{"ok":true,"result":{"message_id":1}}"#
        ))
        .is_ok()
    );
}

#[test]
fn testTruncatingHtmlMessageClosesTagLeftOpenByTruncation() {
    let handler = handler(TelegramBotOptions {
        parse_mode: Some("HTML".to_owned()),
        ..TelegramBotOptions::default()
    });
    let max = TelegramBotHandler::MAX_MESSAGE_LENGTH;
    let message = format!("<code>{}</code>", "a".repeat(max));
    let result = handler.handle_message_length(message.as_bytes());
    let first = &result[0];
    assert_eq!(
        (1, true, true, 1, 1),
        (
            result.len(),
            first.len() <= max,
            first.ends_with("</code> (…truncated)".as_bytes()),
            count(first, b"<code>"),
            count(first, b"</code>")
        )
    );
}

#[test]
fn testSplittingHtmlMessageReopensTagInEveryChunk() {
    let handler = handler(TelegramBotOptions {
        parse_mode: Some("HTML".to_owned()),
        disable_web_page_preview: Some(false),
        disable_notification: Some(true),
        split_long_messages: true,
        ..TelegramBotOptions::default()
    });
    let max = TelegramBotHandler::MAX_MESSAGE_LENGTH;
    let message = format!("<code>{}</code>", "a".repeat(max * 2));
    let result = handler.handle_message_length(message.as_bytes());
    let chunk_checks: Vec<(bool, usize, usize)> = result
        .iter()
        .map(|chunk| {
            (
                chunk.len() <= max,
                count(chunk, b"<code>"),
                count(chunk, b"</code>"),
            )
        })
        .collect();
    let joined: Vec<u8> = result
        .iter()
        .flat_map(|chunk| without_code(chunk))
        .collect();
    assert_eq!(
        (
            true,
            vec![(true, 1, 1); result.len()],
            without_code(message.as_bytes())
        ),
        (result.len() > 1, chunk_checks, joined)
    );
}

#[test]
fn testSplittingMessageDoesNotCutMultibyteCharacters() {
    let handler = handler(TelegramBotOptions {
        disable_notification: Some(false),
        split_long_messages: true,
        delay_between_messages: true,
        ..TelegramBotOptions::default()
    });
    let max = TelegramBotHandler::MAX_MESSAGE_LENGTH;
    let message = format!("a{}", "é".repeat(max));
    let result = handler.handle_message_length(message.as_bytes());
    let chunk_checks: Vec<(bool, bool)> = result
        .iter()
        .map(|chunk| (chunk.len() <= max, str::from_utf8(chunk).is_ok()))
        .collect();
    assert_eq!(
        (true, vec![(true, true); result.len()], message.as_bytes()),
        (result.len() > 1, chunk_checks, result.concat().as_slice())
    );
}
