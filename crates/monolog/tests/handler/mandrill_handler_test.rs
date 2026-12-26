//! `MandrillHandler` has no upstream test. These follow `MandrillHandler.php`:
//! one `send-raw` request with the API key, the raw message and
//! `async=0`; the body is HTML when the content starts with `<`. The raw
//! message is lettre's (see the module documentation).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::url;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::formatter::LineFormatter;
use php2rs_seldaek_monolog::handler::curl::SharedCurlClient;
use php2rs_seldaek_monolog::handler::{
    Email, FormattableHandlerInterface, HandlerInterface, MandrillHandler, MandrillMessage,
};
use rstest::{fixture, rstest};

use super::curl_support::{RecordingClient, requests};
use crate::support::get_record;

/// The message template.
fn template() -> Email {
    Email::new(
        lettre::Message::builder()
            .from("from@example.org".parse().unwrap())
            .to("to@example.org".parse().unwrap()),
    )
    .subject("Alert")
}

#[fixture]
fn client() -> Arc<RecordingClient> {
    Arc::new(RecordingClient::answering("[]"))
}

/// A Mandrill handler on `client` that formats records as their message.
fn handler(client: &Arc<RecordingClient>, format: &str) -> MandrillHandler {
    let handler = MandrillHandler::with_client(
        "apikey",
        template(),
        Level::Error,
        true,
        client.clone() as SharedCurlClient,
    )
    .unwrap();
    handler
        .set_formatter(Arc::new(LineFormatter::new(Some(format), None)))
        .unwrap();
    handler
}

/// The URL, the form fields before and after the raw message, and the
/// raw message of the one request `client` got.
fn sent(client: &RecordingClient) -> (String, bool, bool, String) {
    let request = requests(client).remove(0);
    let body = String::from_utf8(request.post_fields).unwrap();
    let raw = body
        .strip_prefix("key=apikey&raw_message=")
        .and_then(|rest| rest.strip_suffix("&async=0"))
        .map_or_default(|raw| String::from_utf8(url::urldecode(raw.as_bytes())).unwrap());
    (
        request.url,
        body.starts_with("key=apikey&raw_message="),
        body.ends_with("&async=0"),
        raw,
    )
}

#[rstest]
#[case::text("%message%", "Content-Type: text/plain; charset=utf-8", "plain text")]
#[case::html(
    "<b>%message%",
    "Content-Type: text/html; charset=utf-8",
    "<b>plain text"
)]
fn mandrill_posts_the_raw_message(
    client: Arc<RecordingClient>,
    #[case] format: &str,
    #[case] content_type: &str,
    #[case] body: &str,
) {
    handler(&client, format)
        .handle(get_record(Level::Error, "plain text"))
        .unwrap();
    let (url, key, async_, raw) = sent(&client);
    assert_eq!(
        (
            url.as_str(),
            key,
            async_,
            raw.contains(content_type),
            raw.contains("Subject: Alert"),
            raw.contains("Date: "),
            raw.trim_end().ends_with(body),
        ),
        (
            "https://mandrillapp.com/api/1.0/messages/send-raw.json",
            true,
            true,
            true,
            true,
            true,
            true
        )
    );
}

#[rstest]
#[case::message(Some(template()), None)]
#[case::nothing(
    None,
    Some((
        "InvalidArgumentException".to_owned(),
        "You must provide either a Swift_Message instance or a callable returning it".to_owned()
    ))
)]
fn mandrill_takes_a_callable(
    #[case] made: Option<Email>,
    #[case] expected: Option<(String, String)>,
) {
    let result = MandrillHandler::new("apikey", MandrillMessage::Factory(Box::new(move || made)));
    assert_eq!(
        result.err().map(|error| (
            error.class.clone(),
            error.message.to_string_lossy().into_owned()
        )),
        expected
    );
}
