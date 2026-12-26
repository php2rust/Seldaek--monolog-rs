//! `SendGridHandler` has no upstream test. The requests are checked
//! against the ones monolog/monolog 3.14.0 made on PHP 8.4.27
//! (`oracle/recorders/http_handlers.php`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_seldaek_monolog::formatter::LineFormatter;
use php2rs_seldaek_monolog::handler::curl::SharedCurlClient;
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, SendGridHandler, SendGridOptions,
};
use php2rs_seldaek_monolog::{Level, LevelSpec};
use rstest::rstest;

use super::curl_support::{RecordingClient, recorded_record, recorded_requests, requests};

/// A `SendGrid` handler on `client` that formats records with `format`.
fn handler(
    client: &Arc<RecordingClient>,
    api_user: Option<&str>,
    to: &[&str],
    options: SendGridOptions,
    format: &str,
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
        .set_formatter(Arc::new(LineFormatter::new(Some(format), None)))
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
        "%message%",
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

/// The format decides the content type, not what the message starts with.
#[rstest]
#[case::html_format("<p>%message%</p>", "sendgrid_html")]
#[case::html_in_the_message("%message%", "sendgrid_html_message")]
fn send_grid_sends_a_batch_to_its_host(#[case] format: &str, #[case] recorded: &str) {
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
        format,
    );
    handler
        .handle_batch(vec![
            recorded_record(Level::Critical, "<b>html</b>", PhpArray::new(), "test"),
            recorded_record(Level::Error, "second", PhpArray::new(), "test"),
        ])
        .unwrap();
    assert_eq!(requests(&client), recorded_requests(recorded));
}
