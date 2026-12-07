//! The stream functions `SocketHandler` calls: `fsockopen()`,
//! `stream_set_timeout()`, `stream_set_chunk_size()`, `fwrite()`,
//! `stream_get_meta_data()` and `feof()`.
//!
//! PHP's subclasses and tests replace these protected methods; here a
//! [`SocketTransport`] opens a [`SocketStream`], and both can be
//! replaced. [`StdTransport`] is PHP's behaviour on the standard
//! library's sockets, with rustls (and its default aws-lc-rs provider) for `ssl://` and
//! `tls://`.
//!
//! Upstream: none

use std::fmt;
use std::io::{self, ErrorKind, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs, UdpSocket};
#[cfg(unix)]
use std::os::unix::net::{UnixDatagram, UnixStream};
#[expect(
    clippy::disallowed_types,
    reason = "rustls takes its client configuration as an Arc"
)]
use std::sync::Arc;
use std::time::Duration;

use rustls::crypto::aws_lc_rs;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

/// `$errno` and `$errstr` of a failed `fsockopen()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocketError {
    /// `$errno`.
    pub errno: i64,
    /// `$errstr`.
    pub errstr: String,
}

/// An open socket resource.
pub trait SocketStream: Send {
    /// `stream_set_timeout($resource, $seconds, $microseconds)`.
    fn set_timeout(&mut self, timeout: Duration) -> bool;

    /// `stream_set_chunk_size($resource, $size)`: false on failure.
    fn set_chunk_size(&mut self, size: usize) -> bool;

    /// `fwrite($resource, $data)`: the bytes written, `None` for false.
    fn write(&mut self, data: &[u8]) -> Option<usize>;

    /// `stream_get_meta_data($resource)['timed_out']`; `None` when there
    /// is no metadata.
    fn timed_out(&self) -> Option<bool>;

    /// `feof($resource)`: the other party closed the connection.
    fn eof(&mut self) -> bool;

    /// `fread($resource, $length)`: what arrives within the stream's
    /// timeout; nothing when the timeout is zero and no data is there.
    fn read(&mut self, _length: usize) -> Vec<u8> {
        Vec::new()
    }
}

impl fmt::Debug for dyn SocketStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SocketStream")
    }
}

impl fmt::Debug for dyn SocketTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SocketTransport")
    }
}

/// Opens socket resources: `fsockopen()` and `pfsockopen()`.
pub trait SocketTransport: Send + Sync {
    /// `fsockopen($connectionString, -1, $errno, $errstr, $timeout)`, or
    /// `pfsockopen()` when `persistent`.
    fn open(
        &self,
        connection_string: &str,
        persistent: bool,
        timeout: f64,
    ) -> Result<Box<dyn SocketStream>, SocketError>;
}

/// A transport, shared as PHP shares the handler object.
#[expect(
    clippy::disallowed_types,
    reason = "a transport is shared by a handler and its caller"
)]
pub type SharedSocketTransport = Arc<dyn SocketTransport>;

/// PHP's socket transports on the standard library.
///
/// They are `tcp://` (also with no scheme), `udp://`, `ssl://` and `tls://` (rustls with Mozilla's
/// root certificates), and on Unix `unix://` and `udg://`.
/// `pfsockopen()` keeps no connection between processes here: a
/// persistent connection is a normal one that `close()` does not close.
#[derive(Debug, Clone, Copy, Default)]
pub struct StdTransport;

impl SocketTransport for StdTransport {
    fn open(
        &self,
        connection_string: &str,
        _persistent: bool,
        timeout: f64,
    ) -> Result<Box<dyn SocketStream>, SocketError> {
        let (scheme, target) = connection_string
            .split_once("://")
            .unwrap_or(("tcp", connection_string));
        let timeout = duration(timeout);
        match scheme {
            "tcp" => Ok(Box::new(Std::Tcp(connect_tcp(target, timeout)?))),
            "udp" => Ok(Box::new(Std::Udp(connect_udp(target)?))),
            "ssl" | "tls" | "tlsv1.0" | "tlsv1.1" | "tlsv1.2" | "tlsv1.3" => {
                Ok(Box::new(Std::Tls(Box::new(connect_tls(target, timeout)?))))
            }
            #[cfg(unix)]
            "unix" => UnixStream::connect(target)
                .map(|stream| Box::new(Std::Unix(stream)) as Box<dyn SocketStream>)
                .map_err(|error| io_error(&error)),
            #[cfg(unix)]
            "udg" => {
                let socket = UnixDatagram::unbound().map_err(|error| io_error(&error))?;
                socket.connect(target).map_err(|error| io_error(&error))?;
                Ok(Box::new(Std::Udg(socket)))
            }
            _ => Err(SocketError {
                errno: 0,
                errstr: format!(
                    "Unable to find the socket transport \"{scheme}\" - did you forget to enable it when you configured PHP?"
                ),
            }),
        }
    }
}

/// A timeout in seconds; zero or less is none.
fn duration(seconds: f64) -> Option<Duration> {
    (seconds > 0.0).then(|| Duration::from_secs_f64(seconds))
}

fn io_error(error: &io::Error) -> SocketError {
    SocketError {
        errno: error.raw_os_error().map_or(0, i64::from),
        errstr: error.to_string(),
    }
}

/// `host:port`, with `[v6]:port`; PHP's `fsockopen()` needs the port.
fn host_and_port(target: &str) -> Result<(&str, u16), SocketError> {
    let failed = || SocketError {
        errno: 0,
        errstr: "Failed to parse address \"".to_owned() + target + "\"",
    };
    let (host, port) = target.rsplit_once(':').ok_or_else(failed)?;
    let host = host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
        .unwrap_or(host);
    let port = port.parse().map_err(|_| failed())?;
    Ok((host, port))
}

fn connect_tcp(target: &str, timeout: Option<Duration>) -> Result<TcpStream, SocketError> {
    let (host, port) = host_and_port(target)?;
    let addresses = (host, port)
        .to_socket_addrs()
        .map_err(|error| io_error(&error))?;
    let mut last = SocketError {
        errno: 0,
        errstr: "php_network_getaddresses: getaddrinfo failed".to_owned(),
    };
    for address in addresses {
        let connected = timeout.map_or_else(
            || TcpStream::connect(address),
            |timeout| TcpStream::connect_timeout(&address, timeout),
        );
        match connected {
            Ok(stream) => return Ok(stream),
            Err(error) => last = io_error(&error),
        }
    }
    Err(last)
}

fn connect_udp(target: &str) -> Result<UdpSocket, SocketError> {
    let (host, port) = host_and_port(target)?;
    let socket = UdpSocket::bind(("0.0.0.0", 0)).map_err(|error| io_error(&error))?;
    socket
        .connect((host, port))
        .map_err(|error| io_error(&error))?;
    Ok(socket)
}

#[expect(
    clippy::disallowed_types,
    reason = "rustls takes its client configuration as an Arc"
)]
fn connect_tls(
    target: &str,
    timeout: Option<Duration>,
) -> Result<StreamOwned<ClientConnection, TcpStream>, SocketError> {
    let (host, _) = host_and_port(target)?;
    let tcp = connect_tcp(target, timeout)?;
    let roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let tls_error = |error: rustls::Error| SocketError {
        errno: 0,
        errstr: error.to_string(),
    };
    let config = ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(tls_error)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_owned()).map_err(|error| SocketError {
        errno: 0,
        errstr: error.to_string(),
    })?;
    let connection = ClientConnection::new(Arc::new(config), name).map_err(tls_error)?;
    let mut stream = StreamOwned::new(connection, tcp);
    while stream.conn.is_handshaking() {
        stream
            .conn
            .complete_io(&mut stream.sock)
            .map_err(|error| io_error(&error))?;
    }
    Ok(stream)
}

/// The standard library's sockets.
enum Std {
    Tcp(TcpStream),
    Udp(UdpSocket),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
    #[cfg(unix)]
    Unix(UnixStream),
    #[cfg(unix)]
    Udg(UnixDatagram),
}

impl SocketStream for Std {
    fn set_timeout(&mut self, timeout: Duration) -> bool {
        let timeout = (!timeout.is_zero()).then_some(timeout);
        let set = match self {
            Self::Tcp(stream) => stream
                .set_write_timeout(timeout)
                .and_then(|()| stream.set_read_timeout(timeout)),
            Self::Udp(socket) => socket.set_write_timeout(timeout),
            Self::Tls(stream) => stream
                .sock
                .set_write_timeout(timeout)
                .and_then(|()| stream.sock.set_read_timeout(timeout)),
            #[cfg(unix)]
            Self::Unix(stream) => stream
                .set_write_timeout(timeout)
                .and_then(|()| stream.set_read_timeout(timeout)),
            #[cfg(unix)]
            Self::Udg(socket) => socket.set_write_timeout(timeout),
        };
        set.is_ok()
    }

    fn set_chunk_size(&mut self, size: usize) -> bool {
        // PHP's chunk size is the size of its stream buffer; the standard
        // library's sockets have none, so any size is accepted.
        size > 0
    }

    fn write(&mut self, data: &[u8]) -> Option<usize> {
        let written = match self {
            Self::Tcp(stream) => stream.write(data),
            Self::Udp(socket) => socket.send(data),
            Self::Tls(stream) => stream.write(data).and_then(|n| stream.flush().map(|()| n)),
            #[cfg(unix)]
            Self::Unix(stream) => stream.write(data),
            #[cfg(unix)]
            Self::Udg(socket) => socket.send(data),
        };
        written.ok()
    }

    fn timed_out(&self) -> Option<bool> {
        Some(false)
    }

    fn read(&mut self, length: usize) -> Vec<u8> {
        let mut buffer = vec![0; length];
        let read = match self {
            Self::Tcp(stream) => read_within_timeout(stream, &mut buffer),
            Self::Tls(stream) => {
                // a zero timeout reads only what is there: PHP polls
                // with no wait
                let zero = matches!(stream.sock.read_timeout(), Ok(None));
                if zero && stream.sock.set_nonblocking(true).is_err() {
                    return Vec::new();
                }
                let read = io::Read::read(stream.as_mut(), &mut buffer);
                if zero {
                    let _ = stream.sock.set_nonblocking(false);
                }
                read
            }
            #[cfg(unix)]
            Self::Unix(stream) => {
                let zero = matches!(stream.read_timeout(), Ok(None));
                if zero && stream.set_nonblocking(true).is_err() {
                    return Vec::new();
                }
                let read = io::Read::read(stream, &mut buffer);
                if zero {
                    let _ = stream.set_nonblocking(false);
                }
                read
            }
            Self::Udp(_) => Ok(0),
            #[cfg(unix)]
            Self::Udg(_) => Ok(0),
        };
        buffer.truncate(read.unwrap_or(0));
        buffer
    }

    fn eof(&mut self) -> bool {
        match self {
            Self::Tcp(stream) => tcp_eof(stream),
            Self::Tls(stream) => tcp_eof(&stream.sock),
            #[cfg(unix)]
            Self::Unix(stream) => unix_eof(stream),
            Self::Udp(_) => false,
            #[cfg(unix)]
            Self::Udg(_) => false,
        }
    }
}

/// `fread()` on a TCP socket: with no timeout set (PHP's zero), only
/// what is already there.
fn read_within_timeout(stream: &mut TcpStream, buffer: &mut [u8]) -> io::Result<usize> {
    let zero = matches!(stream.read_timeout(), Ok(None));
    if zero {
        stream.set_nonblocking(true)?;
    }
    let read = io::Read::read(stream, buffer);
    if zero {
        let _ = stream.set_nonblocking(false);
    }
    read
}

/// `feof()` on a TCP socket: a read that would block is not the end; a
/// read of zero bytes is.
fn tcp_eof(stream: &TcpStream) -> bool {
    let mut byte = [0];
    if stream.set_nonblocking(true).is_err() {
        return true;
    }
    let eof = match stream.peek(&mut byte) {
        Ok(0) => true,
        Ok(_) => false,
        Err(error) => error.kind() != ErrorKind::WouldBlock,
    };
    let _ = stream.set_nonblocking(false);
    eof
}

/// `feof()` on a Unix stream socket. The standard library cannot peek
/// there, so a byte the other party sent is read and dropped; this
/// handler never reads its socket.
#[cfg(unix)]
fn unix_eof(stream: &mut UnixStream) -> bool {
    let mut byte = [0];
    if stream.set_nonblocking(true).is_err() {
        return true;
    }
    let eof = match io::Read::read(stream, &mut byte) {
        Ok(0) => true,
        Ok(_) => false,
        Err(error) => error.kind() != ErrorKind::WouldBlock,
    };
    let _ = stream.set_nonblocking(false);
    eof
}

impl Drop for Std {
    fn drop(&mut self) {
        if let Self::Tls(stream) = self {
            stream.conn.send_close_notify();
            let _ = stream.conn.complete_io(&mut stream.sock);
            let _ = stream.sock.shutdown(Shutdown::Both);
        }
    }
}
