//! The socket of `SocketHandler`: how it opens and writes a connection.
//!
//! Upstream: none

mod transport;

pub use self::transport::{
    SharedSocketTransport, SocketError, SocketStream, SocketTransport, StdTransport,
};
