//! StreamSocketClientTcpTest.php at graylog2/gelf-php 2.0.2, against a
//! local TCP listener.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/Transport/StreamSocketClientTcpTest.php

use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_graylog2_gelf_php::transport::{SocketClient, StreamSocketClient};
use rstest::{fixture, rstest};

use crate::support::array;

/// The tests that bind 127.0.0.1:12345 run one at a time.
static BIND_TO: Mutex<()> = Mutex::new(());

/// `setUp()`: a server socket on a random port, and a client for it.
struct Fixture {
    server_socket: Option<TcpListener>,
    socket_client: StreamSocketClient,
    port: i64,
}

#[fixture]
fn fixture() -> Fixture {
    let server_socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = i64::from(server_socket.local_addr().unwrap().port());
    Fixture {
        server_socket: Some(server_socket),
        socket_client: StreamSocketClient::new("tcp", "127.0.0.1", port, PhpArray::new()),
        port,
    }
}

impl Fixture {
    /// `stream_socket_accept($this->serverSocket)`.
    fn accept(&self) -> TcpStream {
        let (connection, _) = self.server_socket.as_ref().unwrap().accept().unwrap();
        connection
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        connection
    }
}

/// `fread($connection, $length)`.
fn fread(connection: &mut TcpStream, length: usize) -> Vec<u8> {
    let mut buffer = vec![0; length];
    let read = connection.read(&mut buffer).unwrap_or(0);
    buffer.truncate(read);
    buffer
}

#[rstest]
fn testGetSocket(mut fixture: Fixture) {
    assert!(fixture.socket_client.open().is_ok());
}

#[rstest]
fn testWrite(mut fixture: Fixture) {
    let test_data = b"Hello World!";
    let num_bytes = fixture.socket_client.write(test_data).unwrap();

    // check that message is sent to server
    let mut connection = fixture.accept();
    let read_data = fread(&mut connection, num_bytes);
    assert_eq!(
        (test_data.len(), test_data.to_vec()),
        (num_bytes, read_data)
    );
}

#[rstest]
fn testBadWrite(mut fixture: Fixture) {
    fixture.socket_client.write(b"Hello ").unwrap();
    fixture.server_socket = None;
    thread::sleep(Duration::from_millis(50));
    let mut result = fixture.socket_client.write(b"world!");
    // the reset arrives after the first write that follows it
    if result.is_ok() {
        thread::sleep(Duration::from_millis(50));
        result = fixture.socket_client.write(b"world!");
    }
    let error = result.unwrap_err();
    assert_eq!(
        ("RuntimeException", true),
        (
            error.class.as_str(),
            error
                .message
                .as_bytes()
                .starts_with(b"Failed to write to socket")
        )
    );
}

#[rstest]
fn testMultiWrite(mut fixture: Fixture) {
    // -- first write
    let first = b"First thing in the morning should be to check,";
    let first_count = fixture.socket_client.write(first).unwrap();

    // open connection on server-socket
    let mut server_connection = fixture.accept();
    let first_read = fread(&mut server_connection, first_count);

    // -- second write
    let second = b"if we can write multiple times on the same socket";
    let second_count = fixture.socket_client.write(second).unwrap();
    let second_read = fread(&mut server_connection, second_count);

    assert_eq!(
        (first.len(), first.to_vec(), second.len(), second.to_vec()),
        (first_count, first_read, second_count, second_read)
    );
}

/// Writes `test_data`, has the server echo it and close, and reads
/// `length` bytes.
fn echo(
    fixture: &mut Fixture,
    test_data: &[u8],
    length: impl FnOnce(usize) -> usize,
) -> (usize, Vec<u8>) {
    let num_bytes = fixture.socket_client.write(test_data).unwrap();
    let mut connection = fixture.accept();
    // return input as output
    let input = fread(&mut connection, test_data.len());
    connection.write_all(&input).unwrap();
    drop(connection);
    (
        num_bytes,
        fixture.socket_client.read(length(num_bytes)).unwrap(),
    )
}

#[rstest]
fn testRead(mut fixture: Fixture) {
    let test_data = b"Hello Reader :)";
    assert_eq!(
        (test_data.len(), test_data.to_vec()),
        echo(&mut fixture, test_data, |num_bytes| num_bytes)
    );
}

#[rstest]
fn testReadContents(mut fixture: Fixture) {
    let mut count = [0_u8; 1];
    getrandom::fill(&mut count).unwrap();
    let test_data = "0123456789"
        .repeat(usize::from(count[0] % 10) + 1)
        .into_bytes();
    assert_eq!(
        (test_data.len(), test_data.clone()),
        echo(&mut fixture, &test_data, |_| 1024)
    );
}

#[rstest]
fn testCloseWithoutConnectionWrite(mut fixture: Fixture) {
    // close unopened stream
    fixture.socket_client.close();
    let closed = fixture.socket_client.is_closed();
    fixture.socket_client.write(b"abcd").unwrap();
    let open = !fixture.socket_client.is_closed();
    let mut client = fixture.accept();
    assert_eq!(
        (true, true, b"abcd".to_vec()),
        (closed, open, fread(&mut client, 4))
    );
}

#[rstest]
fn testCloseWrite(mut fixture: Fixture) {
    fixture.socket_client.write(b"abcd").unwrap();
    let open = !fixture.socket_client.is_closed();
    let mut client = fixture.accept();
    let first = fread(&mut client, 4);

    fixture.socket_client.close();
    let closed = fixture.socket_client.is_closed();

    fixture.socket_client.write(b"efgh").unwrap();
    let mut client2 = fixture.accept();
    assert_eq!(
        (true, b"abcd".to_vec(), true, b"efgh".to_vec()),
        (open, first, closed, fread(&mut client2, 4))
    );
}

/// `['socket' => ['bindto' => $testName]]`.
fn bind_to(test_name: &str) -> PhpArray {
    array([(
        "socket",
        Value::Array(array([("bindto", test_name.into())])),
    )])
}

/// Holds the lock of the tests that bind 127.0.0.1:12345.
fn serial() -> MutexGuard<'static, ()> {
    BIND_TO.lock().unwrap()
}

#[rstest]
fn testStreamContext(mut fixture: Fixture) {
    let _serial = serial();
    let test_name = "127.0.0.1:12345";
    let context = bind_to(test_name);
    let mut client = StreamSocketClient::new("tcp", "127.0.0.1", fixture.port, context.clone());
    assert_eq!(
        (context, test_name.to_owned(), true),
        (
            client.get_context(),
            client.local_name().unwrap(),
            fixture.socket_client.local_name().unwrap() != test_name
        )
    );
}

#[rstest]
fn testUpdateStreamContext(mut fixture: Fixture) {
    let _serial = serial();
    let test_name = "127.0.0.1:12346";
    let context = bind_to(test_name);

    let initial = fixture.socket_client.get_context();
    let before = fixture.socket_client.local_name().unwrap();

    fixture.socket_client.close();
    fixture.socket_client.set_context(context.clone()).unwrap();

    assert_eq!(
        (PhpArray::new(), true, context, test_name.to_owned()),
        (
            initial,
            before != test_name,
            fixture.socket_client.get_context(),
            fixture.socket_client.local_name().unwrap()
        )
    );
}

/// The `LogicException` for a change while connected.
fn open_connection_error() -> (String, PhpString) {
    (
        "LogicException".to_owned(),
        "Cannot change socket properties with an open connection".into(),
    )
}

#[rstest]
fn testSetContextFailsAfterConnect(mut fixture: Fixture) {
    // enforce connect
    fixture.socket_client.open().unwrap();
    let error = fixture
        .socket_client
        .set_context(array([("foo", "bar".into())]))
        .unwrap_err();
    assert_eq!(open_connection_error(), (error.class, error.message));
}

#[rstest]
fn testSetConnectTimeoutFailsAfterConnect(mut fixture: Fixture) {
    // enforce connect
    fixture.socket_client.open().unwrap();
    let error = fixture.socket_client.set_connect_timeout(1).unwrap_err();
    assert_eq!(open_connection_error(), (error.class, error.message));
}

#[rstest]
fn testConnectTimeout(mut fixture: Fixture) {
    fixture.socket_client.set_connect_timeout(1).unwrap();
    assert_eq!(1, fixture.socket_client.get_connect_timeout());
}
