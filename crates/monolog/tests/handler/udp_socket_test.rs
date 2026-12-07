//! UdpSocketTest.php at monolog/monolog d7059e4c.
//!
//! PHPUnit mocks `send()` to see the datagram; here the tests check
//! `assemble_message()`, which `write()` passes to `send()`.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/UdpSocketTest.php

use monolog::handler::syslog_udp::{SyslogSocket, UdpSocket};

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
