//! UdpTransportTest.php at graylog2/gelf-php 2.0.2. The socket client
//! and the encoder are test doubles.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/Transport/UdpTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;
use php2rs_graylog2_gelf_php::encoder::{SharedEncoder, shared_encoder};
use php2rs_graylog2_gelf_php::transport::{TransportInterface, UdpTransport};
use rstest::{fixture, rstest};

use crate::support::{MockEncoder, MockMessage, MockSocketClient};

/// `CHUNK_HEADER_LENGTH`.
const CHUNK_HEADER_LENGTH: usize = 12;

/// `$testMessage`: a 300 char string.
fn test_message() -> Vec<u8> {
    "0123456789".repeat(30).into_bytes()
}

/// `setUp()`: an encoder that always returns `$testMessage`, and the
/// mocked socket client.
#[fixture]
fn socket_client() -> MockSocketClient {
    MockSocketClient::default()
}

/// `getTransport($chunkSize)`: the transport with the mocked encoder
/// and socket client.
fn get_transport(socket_client: &MockSocketClient, chunk_size: usize) -> UdpTransport {
    let transport = UdpTransport::new("", 0, chunk_size).unwrap();
    transport.set_message_encoder(shared_encoder(MockEncoder {
        encoded: test_message(),
        ..MockEncoder::default()
    }));
    transport.set_socket_client(Box::new(socket_client.clone()));
    transport
}

#[rstest]
fn testSetEncoder(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client, 0);
    let encoder: SharedEncoder = shared_encoder(MockEncoder::default());
    transport.set_message_encoder(encoder.clone());
    assert!(Arc::ptr_eq(&encoder, &transport.get_message_encoder()));
}

#[rstest]
fn testSendUnchunked(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client, 0);
    transport.send(&MockMessage::default()).unwrap();
    assert_eq!(
        vec![test_message()],
        socket_client.calls.lock().unwrap().writes
    );
}

#[rstest]
fn testSendChunked(socket_client: MockSocketClient) {
    let chunk_size = 20 + CHUNK_HEADER_LENGTH;
    let transport = get_transport(&socket_client, chunk_size);
    let expected_message_count = test_message().len() / (chunk_size - CHUNK_HEADER_LENGTH);

    transport.send(&MockMessage::default()).unwrap();

    let writes = socket_client.calls.lock().unwrap().writes.clone();
    assert_eq!(
        (expected_message_count, true),
        (
            writes.len(),
            writes.iter().all(|data| data.len() <= chunk_size)
        )
    );
}

#[rstest]
fn testInvalidChunkNumber(socket_client: MockSocketClient) {
    let transport = get_transport(&socket_client, CHUNK_HEADER_LENGTH + 1);
    let error = transport.send(&MockMessage::default()).unwrap_err();
    assert_eq!(
        (
            "RuntimeException",
            PhpString::from("Message is too big. Chunk count exceeds 128")
        ),
        (error.class.as_str(), error.message)
    );
}
