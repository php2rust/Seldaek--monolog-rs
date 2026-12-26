//! The standard transport of `SocketHandler` on a local TCP listener.
//! Not an upstream test: PHP's tests mock `fsockopen()`.
//!
//! Upstream: none

use std::io::Read;
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;

use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, SocketHandler, SocketHandlerOptions,
};

use crate::support::{IdentityFormatter, get_record};

#[test]
fn writes_records_to_a_tcp_listener() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut received = String::new();
        stream.read_to_string(&mut received).unwrap();
        received
    });
    let handler =
        SocketHandler::new(&format!("tcp://{address}"), SocketHandlerOptions::default()).unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler.handle(get_record(Level::Warning, "test1")).unwrap();
    handler.handle(get_record(Level::Warning, "test2")).unwrap();
    handler.close().unwrap();
    assert_eq!("test1test2", server.join().unwrap());
}
