//! HttpTransportTest.php at graylog2/gelf-php 2.0.2. The socket client
//! and the encoder are test doubles; PHP reads the private properties
//! through reflection, here through getters.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/Transport/HttpTransportTest.php

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::value::{PhpString, Value};
use php2rs_graylog2_gelf_php::encoder::{SharedEncoder, shared_encoder};
use php2rs_graylog2_gelf_php::transport::{HttpTransport, SslOptions, TransportInterface};
use rstest::{fixture, rstest};

use crate::support::{MockEncoder, MockMessage, MockSocketClient, array};

/// `$testMessage`: a 300 char string.
fn test_message() -> Vec<u8> {
    "0123456789".repeat(30).into_bytes()
}

/// `setUp()`.
#[fixture]
fn socket_client() -> MockSocketClient {
    MockSocketClient::default()
}

/// The mocked encoder: it always returns `$testMessage`.
fn encoder(compressed: bool) -> SharedEncoder {
    shared_encoder(MockEncoder {
        encoded: test_message(),
        compressed,
        ..MockEncoder::default()
    })
}

/// `getTransport()`: the transport with the mocked encoder and socket
/// client.
fn get_transport(socket_client: &MockSocketClient) -> HttpTransport {
    let transport = HttpTransport::default();
    transport.set_message_encoder(encoder(false));
    transport.set_socket_client(Box::new(socket_client.clone()));
    transport
}

/// Queues an answer for the socket client's `read()`.
fn answer(socket_client: &MockSocketClient, response: &str) {
    socket_client
        .calls
        .lock()
        .unwrap()
        .reads
        .push_back(response.as_bytes().to_vec());
}

/// `validateTransport()`: host, port, path, SSL options and
/// authentication.
fn fields(transport: &HttpTransport) -> (String, i64, String, Option<SslOptions>, Option<String>) {
    (
        transport.host().to_owned(),
        transport.port(),
        transport.path().to_owned(),
        transport.ssl_options().cloned(),
        transport.authentication(),
    )
}

#[test]
fn testConstructor() {
    assert_eq!(
        [
            (
                "127.0.0.1".to_owned(),
                12202,
                "/gelf".to_owned(),
                None,
                None
            ),
            ("test.local".to_owned(), 80, String::new(), None, None),
            // path NULL => path: /gelf; port 443 without explicit SSL
            // options => sslOptions: default
            (
                "localhost".to_owned(),
                443,
                "/gelf".to_owned(),
                Some(SslOptions::default()),
                None
            ),
        ],
        [
            fields(&HttpTransport::default()),
            fields(&HttpTransport::new("test.local", 80, "", None)),
            fields(&HttpTransport::new("localhost", 443, "/gelf", None)),
        ]
    );
}

#[test]
fn testFromUrlConstructorInvalidUri() {
    let error = HttpTransport::from_url("-://:-", None).unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException",
            PhpString::from("-://:- is not a valid URL")
        ),
        (error.class.as_str(), error.message)
    );
}

#[test]
fn testFromUrlConstructorInvalidScheme() {
    let error = HttpTransport::from_url("ftp://foobar", None).unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException",
            PhpString::from("ftp://foobar is not a valid http/https URL")
        ),
        (error.class.as_str(), error.message)
    );
}

#[rstest]
#[case::http("HTTP://localhost", None, ("localhost", 80, "", None, None))]
#[case::port("http://localhost:1234", None, ("localhost", 1234, "", None, None))]
#[case::path("http://localhost/abc", None, ("localhost", 80, "/abc", None, None))]
#[case::port_and_path("http://localhost:1234/abc", None, ("localhost", 1234, "/abc", None, None))]
#[case::user("http://user@localhost", None, ("localhost", 80, "", None, Some("user:")))]
#[case::user_and_password("http://user:pass@localhost", None, ("localhost", 80, "", None, Some("user:pass")))]
#[case::https("https://localhost", None, ("localhost", 443, "", Some(SslOptions::default()), None))]
#[case::https_options("HTTPS://localhost", Some(unverified()), ("localhost", 443, "", Some(unverified()), None))]
fn testFromUrlConstructor(
    #[case] url: &str,
    #[case] ssl_options: Option<SslOptions>,
    #[case] expected: (&str, i64, &str, Option<SslOptions>, Option<&str>),
) {
    let transport = HttpTransport::from_url(url, ssl_options).unwrap();
    assert_eq!(
        (
            expected.0.to_owned(),
            expected.1,
            expected.2.to_owned(),
            expected.3,
            expected.4.map(str::to_owned)
        ),
        fields(&transport)
    );
}

/// SSL options that do not verify the peer.
fn unverified() -> SslOptions {
    let mut options = SslOptions::default();
    options.set_verify_peer(false);
    options
}

#[test]
fn testSslOptionsAreUsed() {
    let transport = HttpTransport::new("localhost", 12345, "/gelf", Some(unverified()));
    assert_eq!(
        unverified().to_stream_context(Some("localhost")),
        transport.get_context()
    );
}

#[rstest]
fn testSetEncoder(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    let encoder: SharedEncoder = shared_encoder(MockEncoder::default());
    transport.set_message_encoder(encoder.clone());
    assert!(Arc::ptr_eq(&encoder, &transport.get_message_encoder()));
}

#[rstest]
fn testEmptyResponseException(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    let error = transport.send(&MockMessage::default()).unwrap_err();
    assert_eq!(
        (
            "RuntimeException",
            PhpString::from(
                "Graylog-Server didn't answer properly, expected 'HTTP/1.x 202 Accepted', response is ''"
            )
        ),
        (error.class.as_str(), error.message)
    );
}

/// The request for `$testMessage`, with extra header lines.
fn request(extra_headers: &str) -> Vec<u8> {
    let mut request = format!(
        "POST /gelf HTTP/1.1\r\nHost: 127.0.0.1:12202\r\nContent-Length: 300\r\nContent-Type: application/json\r\nConnection: Keep-Alive\r\nAccept: */*\r\n{extra_headers}\r\n"
    )
    .into_bytes();
    request.extend_from_slice(&test_message());
    request
}

#[rstest]
fn testSendUncompressed(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    answer(&socket_client, "HTTP/1.1 202 Accepted\r\n\r\n");

    transport.send(&MockMessage::default()).unwrap();

    let calls = socket_client.calls.lock().unwrap();
    assert_eq!(
        (vec![request("")], 1),
        (calls.writes.clone(), calls.read_count)
    );
}

#[rstest]
fn testAuthentication(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    transport.set_authentication("test", "test");
    answer(&socket_client, "HTTP/1.1 202 Accepted\r\n\r\n");

    transport.send(&MockMessage::default()).unwrap();

    let header = format!("Authorization: Basic {}", STANDARD.encode("test:test"));
    let calls = socket_client.calls.lock().unwrap();
    let written = String::from_utf8_lossy(&calls.writes[0]).into_owned();
    assert_eq!(
        (1, true, 1),
        (
            calls.writes.len(),
            written.contains(&header),
            calls.read_count
        )
    );
}

#[rstest]
fn testProxy(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    transport
        .set_proxy("tcp://proxy.example.com:5100", true)
        .unwrap();
    let contexts = socket_client.calls.lock().unwrap().contexts.clone();
    assert_eq!(
        vec![Some(Value::Array(array([
            ("proxy", "tcp://proxy.example.com:5100".into()),
            ("request_fulluri", true.into()),
        ])))],
        contexts
            .iter()
            .map(|context| context.get(&"http".into()).cloned())
            .collect::<Vec<_>>()
    );
}

#[rstest]
fn testSendCompressed(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    answer(&socket_client, "HTTP/1.1 202 Accepted\r\n\r\n");
    transport.set_message_encoder(encoder(true));

    transport.send(&MockMessage::default()).unwrap();

    let calls = socket_client.calls.lock().unwrap();
    assert_eq!(
        (vec![request("Content-Encoding: gzip\r\n")], 1),
        (calls.writes.clone(), calls.read_count)
    );
}

#[rstest]
fn testCloseSocketOnHttpOneZero(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    answer(&socket_client, "HTTP/1.0 202 Accepted\r\n\r\n");
    transport.send(&MockMessage::default()).unwrap();
    let calls = socket_client.calls.lock().unwrap();
    assert_eq!((1, 1), (calls.read_count, calls.closes));
}

#[rstest]
fn testCloseSocketOnConnectionClose(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    answer(
        &socket_client,
        "HTTP/1.1 202 Accepted\r\nConnection: Close\r\n\r\n",
    );
    transport.send(&MockMessage::default()).unwrap();
    let calls = socket_client.calls.lock().unwrap();
    assert_eq!((1, 1), (calls.read_count, calls.closes));
}

#[rstest]
fn testConnectTimeout(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    socket_client.calls.lock().unwrap().connect_timeout = 123;
    let timeout = transport.get_connect_timeout();
    transport.set_connect_timeout(123).unwrap();
    assert_eq!(
        (123, vec![123]),
        (
            timeout,
            socket_client
                .calls
                .lock()
                .unwrap()
                .set_connect_timeouts
                .clone()
        )
    );
}
