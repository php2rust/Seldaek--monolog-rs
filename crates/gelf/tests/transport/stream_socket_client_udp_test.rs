//! StreamSocketClientUdpTest.php at graylog2/gelf-php 2.0.2, against a
//! local UDP socket.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/Transport/StreamSocketClientUdpTest.php

use std::net::UdpSocket;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_graylog2_gelf_php::transport::{SocketClient, StreamSocketClient};
use rstest::{fixture, rstest};

/// `setUp()`: a server socket on a random port, and a client for it.
#[fixture]
fn fixture() -> (UdpSocket, StreamSocketClient) {
    let server_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = i64::from(server_socket.local_addr().unwrap().port());
    (
        server_socket,
        StreamSocketClient::new("udp", "127.0.0.1", port, PhpArray::new()),
    )
}

#[test]
fn testInvalidConstructorArguments() {
    let mut client = StreamSocketClient::new("not-a-scheme", "not-a-host", -1, PhpArray::new());
    let error = client.open().unwrap_err();
    assert_eq!("RuntimeException", error.class);
}

#[rstest]
fn testGetSocket(fixture: (UdpSocket, StreamSocketClient)) {
    let (_server_socket, mut socket_client) = fixture;
    assert!(socket_client.open().is_ok());
}

#[rstest]
fn testWrite(fixture: (UdpSocket, StreamSocketClient)) {
    let (server_socket, mut socket_client) = fixture;
    let test_data = b"Hello World!";
    let num_bytes = socket_client.write(test_data).unwrap();

    // check that message is sent to server
    let mut buffer = vec![0; num_bytes];
    let read = server_socket.recv(&mut buffer).unwrap();
    buffer.truncate(read);
    assert_eq!((test_data.len(), test_data.to_vec()), (num_bytes, buffer));
}
