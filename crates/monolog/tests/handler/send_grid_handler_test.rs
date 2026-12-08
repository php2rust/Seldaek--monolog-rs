//! `SendGridHandler` has no upstream test. The requests are checked
//! against the ones monolog/monolog 3.12.1 made on PHP 8.4.27
//! (`oracle/recorders/http_handlers.php`).
//!
//! Upstream: none

use std::sync::Arc;

use monolog::formatter::LineFormatter;
use monolog::handler::curl::SharedCurlClient;
use monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, SendGridHandler, SendGridOptions,
};
use monolog::{Level, LevelSpec};
use php_value::PhpArray;
use rstest::rstest;

use super::curl_support::{RecordingClient, recorded_record, recorded_requests, requests};

/// A `SendGrid` handler on `client` that formats records as their message.
fn handler(
    client: &Arc<RecordingClient>,
    api_user: Option<&str>,
    to: &[&str],
    options: SendGridOptions,
) -> SendGridHandler {
    let handler = SendGridHandler::with_client(
        api_user,
        "apikey",
        ("from@example.com", to, "Subject"),
        options,
        client.clone() as SharedCurlClient,
    )
    .unwrap();
    handler
        .set_formatter(Arc::new(LineFormatter::new(Some("%message%"), None)))
        .unwrap();
    handler
}

#[rstest]
fn send_grid_sends_text_to_each_recipient() {
    let client = Arc::new(RecordingClient::answering(""));
    let handler = handler(
        &client,
        None,
        &["to1@example.com", "to2@example.com"],
        SendGridOptions::default(),
    );
    handler
        .handle(recorded_record(
            Level::Error,
            "plain text",
            PhpArray::new(),
            "test",
        ))
        .unwrap();
    assert_eq!(requests(&client), recorded_requests("sendgrid_text"));
}

#[rstest]
fn send_grid_sends_a_batch_as_html_to_its_host() {
    let client = Arc::new(RecordingClient::answering(""));
    let handler = handler(
        &client,
        Some("user"),
        &["to@example.com"],
        SendGridOptions {
            level: LevelSpec::Level(Level::Error),
            bubble: true,
            api_host: "api.eu.sendgrid.com".to_owned(),
        },
    );
    handler
        .handle_batch(vec![
            recorded_record(Level::Critical, "<b>html</b>", PhpArray::new(), "test"),
            recorded_record(Level::Error, "second", PhpArray::new(), "test"),
        ])
        .unwrap();
    assert_eq!(requests(&client), recorded_requests("sendgrid_html"));
}
