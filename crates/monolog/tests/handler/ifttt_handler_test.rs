//! `IFTTTHandler` has no upstream test. The request is checked against
//! the one monolog/monolog 3.14.0 made on PHP 8.4.27
//! (`oracle/recorders/http_handlers.php`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::curl::SharedCurlClient;
use php2rs_seldaek_monolog::handler::{HandlerInterface, IftttHandler};
use rstest::rstest;

use super::curl_support::{RecordingClient, recorded_record, recorded_requests, requests};

#[rstest]
fn ifttt_posts_channel_level_and_message() {
    let client = Arc::new(RecordingClient::answering(""));
    let handler = IftttHandler::with_client(
        "event",
        "secret",
        Level::Error,
        true,
        client.clone() as SharedCurlClient,
    )
    .unwrap();
    handler
        .handle(recorded_record(
            Level::Error,
            "Something \"bad\"",
            PhpArray::new(),
            "app",
        ))
        .unwrap();
    assert_eq!(requests(&client), recorded_requests("ifttt"));
}
