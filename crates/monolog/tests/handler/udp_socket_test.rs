//! UdpSocketTest.php at monolog/monolog e371dd28.
//!
//! PHPUnit mocks `send()` to see the datagram; here the tests check
//! `assemble_message()`, which `write()` passes to `send()`.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/UdpSocketTest.php

use std::net;
use std::time::Duration;

use php2rs_seldaek_monolog::handler::syslog_udp::{SyslogSocket, UdpSocket};
use rstest::rstest;

fn derp(count: usize) -> String {
    "derp".repeat(count)
}

#[test]
fn testWeDoNotTruncateShortMessages() {
    let socket = UdpSocket::new("lol", 514, None);
    assert_eq!(
        b"HEADER: The quick brown fox jumps over the lazy dog".to_vec(),
        socket.assemble_message(b"The quick brown fox jumps over the lazy dog", b"HEADER: ")
    );
}

#[test]
fn testLongMessagesAreTruncated() {
    let socket = UdpSocket::new("lol", 514, None);
    let expected = format!("HEADER{}d", derp(16254));
    assert_eq!(
        expected.into_bytes(),
        socket.assemble_message(derp(20000).as_bytes(), b"HEADER")
    );
}

#[test]
fn testCustomMaxLengthTruncatesEarlier() {
    let socket = UdpSocket::new("lol", 514, Some(10));
    assert_eq!(
        b"HD:abcdefg".to_vec(),
        socket.assemble_message(b"abcdefghij", b"HD:")
    );
}

#[test]
fn testDefaultMaxLengthIsUsedWhenNotSpecified() {
    let socket = UdpSocket::new("lol", 514, None);
    let expected = format!("HEADER{}d", derp(16254));
    assert_eq!(
        expected.into_bytes(),
        socket.assemble_message(derp(20000).as_bytes(), b"HEADER")
    );
}

#[test]
fn testDoubleCloseDoesNotError() {
    let socket = UdpSocket::new("127.0.0.1", 514, None);
    socket.close();
    socket.close();
}

#[test]
fn testWriteAfterCloseReopened() {
    let socket = UdpSocket::new("127.0.0.1", 514, None);
    socket.close();
    assert!(socket.write(b"foo", b"HEADER").is_ok());
}

#[rstest]
#[case::ipv4("127.0.0.1")]
#[case::ipv6("::1")]
fn testSendsToAddress(#[case] ip: &str) {
    let Ok(server) = net::UdpSocket::bind((ip, 0)) else {
        // PHPUnit skips the test: the address is not available
        return;
    };
    server
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();

    let socket = UdpSocket::new(ip, server.local_addr().unwrap().port(), None);
    socket.write(b"foo", b"HEADER: ").unwrap();
    socket.close();

    let mut data = [0; 100];
    let length = server.recv(&mut data).unwrap();
    assert_eq!(b"HEADER: foo", &data[..length]);
}
