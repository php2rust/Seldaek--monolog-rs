//! `LogglyHandler` has no upstream test. The requests are checked against
//! the ones monolog/monolog 3.14.0 made on PHP 8.4.27
//! (`oracle/recorders/http_handlers.php`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::curl::SharedCurlClient;
use php2rs_seldaek_monolog::handler::{HandlerInterface, LogglyHandler, LogglyTag};
use rstest::{fixture, rstest};

use super::curl_support::{RecordingClient, recorded_record, recorded_requests, requests};
use crate::support::array;

#[fixture]
fn client() -> Arc<RecordingClient> {
    Arc::new(RecordingClient::answering(""))
}

/// `new LogglyHandler('token', $level)` on `client`.
fn handler(client: &Arc<RecordingClient>, level: Level) -> LogglyHandler {
    LogglyHandler::with_client("token", level, true, client.clone() as SharedCurlClient).unwrap()
}

#[rstest]
fn loggly_sends_a_record_to_the_single_endpoint(client: Arc<RecordingClient>) {
    handler(&client, Level::Debug)
        .handle(recorded_record(
            Level::Info,
            "one",
            array([("user", "x".into())]),
            "test",
        ))
        .unwrap();
    assert_eq!(requests(&client), recorded_requests("loggly_single"));
}

#[rstest]
fn loggly_sends_its_tags(client: Arc<RecordingClient>) {
    let handler = handler(&client, Level::Debug);
    handler.set_tag("first");
    handler.add_tag(["second", "first", "third"]);
    handler
        .handle(recorded_record(
            Level::Warning,
            "test",
            PhpArray::new(),
            "test",
        ))
        .unwrap();
    handler.set_tag("");
    handler
        .handle(recorded_record(
            Level::Error,
            "untagged",
            PhpArray::new(),
            "test",
        ))
        .unwrap();
    assert_eq!(requests(&client), recorded_requests("loggly_tags"));
}

#[rstest]
fn loggly_sends_a_batch_to_the_bulk_endpoint(client: Arc<RecordingClient>) {
    let handler = handler(&client, Level::Info);
    let record = |level, message| recorded_record(level, message, PhpArray::new(), "test");
    handler
        .handle_batch(vec![
            record(Level::Debug, "skipped"),
            record(Level::Info, "one"),
            record(Level::Error, "two"),
        ])
        .unwrap();
    handler
        .handle_batch(vec![record(Level::Debug, "skipped")])
        .unwrap();
    assert_eq!(requests(&client), recorded_requests("loggly_batch"));
}

#[rstest]
#[case::empty_string(LogglyTag::from(""), vec![])]
#[case::string(LogglyTag::from("a"), vec!["a".to_owned()])]
#[case::empty_array(LogglyTag::Many(vec![]), vec![])]
#[case::array(LogglyTag::from(["a", "b"]), vec!["a".to_owned(), "b".to_owned()])]
fn loggly_set_tag(
    client: Arc<RecordingClient>,
    #[case] tag: LogglyTag,
    #[case] expected: Vec<String>,
) {
    let handler = handler(&client, Level::Debug);
    handler.set_tag("old");
    handler.set_tag(tag);
    assert_eq!(handler.get_tag(), expected);
}
