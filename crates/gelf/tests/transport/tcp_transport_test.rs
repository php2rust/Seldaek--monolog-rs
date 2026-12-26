//! TcpTransportTest.php at graylog2/gelf-php 2.0.2. The socket client
//! and the encoder are test doubles; PHP reads the private properties
//! through reflection, here through getters.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/Transport/TcpTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;
use php2rs_graylog2_gelf_php::encoder::{
    CompressedJsonEncoder, JsonEncoder, SharedEncoder, shared_encoder,
};
use php2rs_graylog2_gelf_php::transport::{SslOptions, TcpTransport, TransportInterface};
use rstest::{fixture, rstest};

use crate::support::{MockEncoder, MockMessage, MockSocketClient};

/// `$testMessage`: a 300 char string.
fn test_message() -> Vec<u8> {
    "0123456789".repeat(30).into_bytes()
}

/// `setUp()`.
#[fixture]
fn socket_client() -> MockSocketClient {
    MockSocketClient::default()
}

/// `getTransport()`: the transport with an encoder that always returns
/// `$testMessage`, and the mocked socket client.
fn get_transport(socket_client: &MockSocketClient) -> TcpTransport {
    let transport = TcpTransport::new("", 0, None);
    transport
        .set_message_encoder(shared_encoder(MockEncoder {
            encoded: test_message(),
            no_null_byte: true,
            ..MockEncoder::default()
        }))
        .unwrap();
    transport.set_socket_client(Box::new(socket_client.clone()));
    transport
}

/// `validateTransport()`: host, port and SSL options.
fn fields(transport: &TcpTransport) -> (String, i64, Option<SslOptions>) {
    (
        transport.host().to_owned(),
        transport.port(),
        transport.ssl_options().cloned(),
    )
}

#[test]
fn testConstructor() {
    assert_eq!(
        [
            ("127.0.0.1".to_owned(), 12201, None),
            ("test.local".to_owned(), 2202, None),
            // port 12202 without explicit SSL options => sslOptions: default
            ("localhost".to_owned(), 12202, Some(SslOptions::default())),
        ],
        [
            fields(&TcpTransport::default()),
            fields(&TcpTransport::new("test.local", 2202, None)),
            fields(&TcpTransport::new("localhost", 12202, None)),
        ]
    );
}

#[test]
fn testSslOptionsAreUsed() {
    let mut ssl_options = SslOptions::default();
    ssl_options.set_verify_peer(false);
    let transport = TcpTransport::new("localhost", 12202, Some(ssl_options.clone()));
    assert_eq!(
        ssl_options.to_stream_context(Some("localhost")),
        transport.get_context()
    );
}

#[rstest]
fn testSetEncoder(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    let encoder: SharedEncoder = shared_encoder(MockEncoder {
        no_null_byte: true,
        ..MockEncoder::default()
    });
    transport.set_message_encoder(encoder.clone()).unwrap();
    assert!(Arc::ptr_eq(&encoder, &transport.get_message_encoder()));
}

#[rstest]
fn testSend(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    transport.send(&MockMessage::default()).unwrap();

    // TCP protocol requires every message to be terminated with \0
    let mut expected = test_message();
    expected.push(0);
    assert_eq!(vec![expected], socket_client.calls.lock().unwrap().writes);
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

#[rstest]
fn testNonNullSafeEncoderFails(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    let error = transport
        .set_message_encoder(shared_encoder(CompressedJsonEncoder::default()))
        .unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException",
            PhpString::from("TcpTransport only works with NoNullByteEncoderInterface encoders")
        ),
        (error.class.as_str(), error.message)
    );
}

#[rstest]
fn testSafeEncoderSucceeds(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client);
    let encoder: SharedEncoder = shared_encoder(JsonEncoder);
    let no_null_byte = encoder.is_no_null_byte();
    transport.set_message_encoder(encoder.clone()).unwrap();
    assert_eq!(
        (true, true),
        (
            no_null_byte,
            Arc::ptr_eq(&encoder, &transport.get_message_encoder())
        )
    );
}
