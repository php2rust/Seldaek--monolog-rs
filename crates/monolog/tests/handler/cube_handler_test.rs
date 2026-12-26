//! `CubeHandler` has no upstream test. The requests and errors are checked
//! against the ones monolog/monolog 3.14.0 gave on PHP 8.4.27
//! (`oracle/recorders/http_handlers.php`); the UDP case sends to a local
//! socket.
//!
//! Upstream: none

use std::net::UdpSocket;
use std::sync::Arc;
use std::time::Duration;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::curl::SharedCurlClient;
use php2rs_seldaek_monolog::handler::{CubeHandler, HandlerInterface};
use rstest::rstest;

use super::curl_support::{
    RecordingClient, recorded, recorded_record, recorded_requests, requests,
};
use crate::support::array;

#[rstest]
fn cube_posts_events_over_http() {
    let client = Arc::new(RecordingClient::answering(""));
    let handler = CubeHandler::with_client(
        "http://localhost:1080",
        Level::Debug,
        true,
        client.clone() as SharedCurlClient,
    )
    .unwrap();
    handler
        .handle(recorded_record(
            Level::Warning,
            "test",
            array([("type", "custom".into()), ("user", "x".into())]),
            "test",
        ))
        .unwrap();
    handler
        .handle(recorded_record(
            Level::Info,
            "test",
            array([("n", 1.into())]),
            "chan",
        ))
        .unwrap();
    assert_eq!(requests(&client), recorded_requests("cube_http"));
}

#[rstest]
fn cube_sends_events_over_udp() {
    let server = UdpSocket::bind("127.0.0.1:0").unwrap();
    server
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let port = server.local_addr().unwrap().port();
    let handler = CubeHandler::new(&format!("udp://127.0.0.1:{port}")).unwrap();
    handler
        .handle(recorded_record(
            Level::Error,
            "test",
            array([("type", "custom".into())]),
            "test",
        ))
        .unwrap();
    let mut buffer = [0_u8; 1024];
    let received = server.recv(&mut buffer).unwrap();
    let expected = recorded("cube_udp")
        .as_array()
        .and_then(|packets| packets.get(&0.into()))
        .and_then(Value::as_array)
        .and_then(|packet| packet.get(&"udp".into()))
        .cloned()
        .unwrap();
    assert_eq!(Value::string(&buffer[..received]), expected);
}

#[rstest]
#[case::no_port("udp://localhost")]
#[case::other_scheme("ftp://localhost:21")]
#[case::not_a_url("not a url")]
fn cube_rejects_invalid_urls(#[case] url: &str) {
    let error = CubeHandler::new(url).unwrap_err();
    let expected = recorded("cube_errors")
        .as_array()
        .and_then(|errors| errors.get(&url.into()))
        .cloned()
        .unwrap();
    assert_eq!(
        Value::Array(PhpArray::list([
            error.class.as_str().into(),
            Value::String(error.message.clone()),
        ])),
        expected
    );
}
