//! SocketHandlerTest.php at monolog/monolog e371dd28.
//!
//! PHPUnit mocks the protected stream methods; here a [`MockTransport`]
//! replaces them, and `testInvalidHostname` uses the real transport.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/SocketHandlerTest.php

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, SocketHandler, SocketHandlerOptions,
};

use super::socket_support::{Fwrite, MockTransport};
use crate::support::{IdentityFormatter, get_record};

/// `createHandler($connectionString)`.
fn create_handler(connection_string: &str) -> SocketHandler {
    let handler = SocketHandler::new(connection_string, SocketHandlerOptions::default()).unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler
}

/// `setMockHandler()`.
fn set_mock_handler(transport: &MockTransport) -> SocketHandler {
    let handler = SocketHandler::with_transport(
        "localhost:1234",
        SocketHandlerOptions::default(),
        Arc::new(transport.clone()),
    )
    .unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler
}

/// `writeRecord($string)`.
fn write_record(handler: &SocketHandler, string: &'static str) -> Result<bool, Thrown> {
    handler.handle(get_record(Level::Warning, string))
}

/// An `fwrite()` that answers from `map` by the data it gets.
fn fwrite_map(map: &'static [(&'static str, Option<usize>)]) -> Fwrite {
    Arc::new(move |data, _| {
        map.iter()
            .find(|(key, _)| key.as_bytes() == data)
            .and_then(|(_, written)| *written)
    })
}

#[test]
fn testInvalidHostname() {
    let handler = create_handler("garbage://here");
    let thrown = handler
        .handle(get_record(Level::Warning, "data"))
        .unwrap_err();
    assert_eq!("UnexpectedValueException", thrown.class);
}

#[test]
fn testBadConnectionTimeout() {
    let handler = create_handler("localhost:1234");
    let thrown = handler.set_connection_timeout(-1.0).unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException",
            "Timeout must be 0 or a positive float (got -1)".to_owned()
        ),
        (thrown.class.as_str(), thrown.message.to_string())
    );
}

#[test]
fn testSetConnectionTimeout() {
    let handler = create_handler("localhost:1234");
    handler.set_connection_timeout(10.1).unwrap();
    assert!((handler.get_connection_timeout() - 10.1).abs() < f64::EPSILON);
}

#[test]
fn testBadTimeout() {
    let handler = create_handler("localhost:1234");
    let thrown = handler.set_timeout(-1.0).unwrap_err();
    assert_eq!("InvalidArgumentException", thrown.class);
}

#[test]
fn testSetTimeout() {
    let handler = create_handler("localhost:1234");
    handler.set_timeout(10.25).unwrap();
    assert!((handler.get_timeout() - 10.25).abs() < f64::EPSILON);
}

#[test]
fn testSetWritingTimeout() {
    let handler = create_handler("localhost:1234");
    handler.set_writing_timeout(10.25).unwrap();
    assert!((handler.get_writing_timeout() - 10.25).abs() < f64::EPSILON);
}

#[test]
fn testSetChunkSize() {
    let handler = create_handler("localhost:1234");
    handler.set_chunk_size(1025);
    assert_eq!(Some(1025), handler.get_chunk_size());
}

#[test]
fn testSetConnectionString() {
    let handler = create_handler("tcp://localhost:9090");
    assert_eq!("tcp://localhost:9090", handler.get_connection_string());
}

#[test]
fn testExceptionIsThrownOnFsockopenError() {
    let transport = MockTransport {
        fsockopen_fails: true,
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    let thrown = write_record(&handler, "Hello world").unwrap_err();
    assert_eq!(
        ("UnexpectedValueException", 1),
        (
            thrown.class.as_str(),
            transport.opens.load(Ordering::SeqCst)
        )
    );
}

#[test]
fn testExceptionIsThrownOnPfsockopenError() {
    let transport = MockTransport {
        pfsockopen_fails: true,
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    handler.set_persistent(true);
    let thrown = write_record(&handler, "Hello world").unwrap_err();
    assert_eq!(
        ("UnexpectedValueException", 1),
        (
            thrown.class.as_str(),
            transport.opens.load(Ordering::SeqCst)
        )
    );
}

#[test]
fn testExceptionIsThrownIfCannotSetTimeout() {
    let transport = MockTransport {
        set_timeout: false,
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    let thrown = write_record(&handler, "Hello world").unwrap_err();
    assert_eq!(
        (
            "UnexpectedValueException",
            "Failed setting timeout with stream_set_timeout()".to_owned()
        ),
        (thrown.class.as_str(), thrown.message.to_string())
    );
}

#[test]
fn testExceptionIsThrownIfCannotSetChunkSize() {
    let transport = MockTransport {
        set_chunk_size: false,
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    handler.set_chunk_size(8192);
    let thrown = write_record(&handler, "Hello world").unwrap_err();
    assert_eq!(
        (
            "UnexpectedValueException",
            "Failed setting chunk size with stream_set_chunk_size()".to_owned()
        ),
        (thrown.class.as_str(), thrown.message.to_string())
    );
}

#[test]
fn testWriteFailsOnIfFwriteReturnsFalse() {
    let transport = MockTransport {
        fwrite: Some(fwrite_map(&[("Hello world", Some(6)), ("world", None)])),
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    let thrown = write_record(&handler, "Hello world").unwrap_err();
    assert_eq!(
        ("RuntimeException", 2),
        (
            thrown.class.as_str(),
            transport.memory.writes.load(Ordering::SeqCst)
        )
    );
}

#[test]
fn testWriteFailsIfStreamTimesOut() {
    let transport = MockTransport {
        fwrite: Some(fwrite_map(&[("Hello world", Some(6)), ("world", Some(5))])),
        timed_out: Some(true),
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    let thrown = write_record(&handler, "Hello world").unwrap_err();
    assert_eq!(
        ("RuntimeException", 1, 1),
        (
            thrown.class.as_str(),
            transport.memory.writes.load(Ordering::SeqCst),
            transport.memory.metadata_calls.load(Ordering::SeqCst)
        )
    );
}

#[test]
fn testWriteFailsOnIncompleteWrite() {
    let transport = MockTransport {
        fwrite: Some(Arc::new(|_, memory| {
            memory.close();
            Some("Hello".len())
        })),
        timed_out: Some(false),
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    let thrown = write_record(&handler, "Hello world").unwrap_err();
    assert_eq!(
        ("RuntimeException", 1, 1),
        (
            thrown.class.as_str(),
            transport.memory.writes.load(Ordering::SeqCst),
            transport.memory.metadata_calls.load(Ordering::SeqCst)
        )
    );
}

#[test]
fn testWriteWithMemoryFile() {
    let transport = MockTransport::default();
    let handler = set_mock_handler(&transport);
    write_record(&handler, "test1").unwrap();
    write_record(&handler, "test2").unwrap();
    write_record(&handler, "test3").unwrap();
    assert_eq!("test1test2test3", transport.memory.contents());
}

#[test]
fn testWriteWithMock() {
    let transport = MockTransport {
        fwrite: Some(fwrite_map(&[("Hello world", Some(6)), ("world", Some(5))])),
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    write_record(&handler, "Hello world").unwrap();
    assert_eq!(2, transport.memory.writes.load(Ordering::SeqCst));
}

#[test]
fn testClose() {
    let transport = MockTransport::default();
    let handler = set_mock_handler(&transport);
    write_record(&handler, "Hello world").unwrap();
    let before = transport.memory.is_resource();
    handler.close().unwrap();
    assert_eq!((true, false), (before, transport.memory.is_resource()));
}

#[test]
fn testCloseDoesNotClosePersistentSocket() {
    let transport = MockTransport::default();
    let handler = set_mock_handler(&transport);
    handler.set_persistent(true);
    write_record(&handler, "Hello world").unwrap();
    let before = transport.memory.is_resource();
    handler.close().unwrap();
    assert_eq!((true, true), (before, transport.memory.is_resource()));
}

#[test]
fn testAvoidInfiniteLoopWhenNoDataIsWrittenForAWritingTimeoutSeconds() {
    let transport = MockTransport {
        fwrite: Some(Arc::new(|_, _| Some(0))),
        timed_out: Some(false),
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    handler.set_writing_timeout(1.0).unwrap();
    let thrown = write_record(&handler, "Hello world").unwrap_err();
    assert_eq!("RuntimeException", thrown.class);
}

#[test]
fn testWritingTimeoutIsActuallyWaitedOutBeforeThrowing() {
    let transport = MockTransport {
        fwrite: Some(Arc::new(|_, _| Some(0))),
        timed_out: Some(false),
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    handler.set_writing_timeout(0.3).unwrap();
    let start = Instant::now();
    let thrown = write_record(&handler, "Hello world").unwrap_err();
    let elapsed = start.elapsed().as_secs_f64();
    assert_eq!(
        (true, true),
        (
            thrown
                .message
                .to_string()
                .contains("Write timed-out, no data sent"),
            elapsed > 0.15
        )
    );
}

#[test]
fn testSocketIsClosedWhenFwriteReturnsFalse() {
    let transport = MockTransport {
        fwrite: Some(Arc::new(|_, _| None)),
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    let thrown = write_record(&handler, "Hello world").unwrap_err();
    // the next write must reconnect instead of reusing the failed socket
    assert_eq!(
        ("RuntimeException", 1, false),
        (
            thrown.class.as_str(),
            transport.memory.writes.load(Ordering::SeqCst),
            handler.is_connected()
        )
    );
}

#[test]
fn testSocketIsClosedWhenStreamTimesOut() {
    let transport = MockTransport {
        fwrite: Some(Arc::new(|_, _| Some(6))),
        timed_out: Some(true),
        ..MockTransport::default()
    };
    let handler = set_mock_handler(&transport);
    let thrown = write_record(&handler, "Hello world").unwrap_err();
    // the next write must reconnect instead of reusing the timed-out socket
    assert_eq!(
        ("RuntimeException", 1, 1, false),
        (
            thrown.class.as_str(),
            transport.memory.writes.load(Ordering::SeqCst),
            transport.memory.metadata_calls.load(Ordering::SeqCst),
            handler.is_connected()
        )
    );
}
