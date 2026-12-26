//! `UdpSocket`: sends syslog datagrams, over UDP or (port 0) to a Unix
//! socket.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/SyslogUdp/UdpSocket.php

use std::net::{self, ToSocketAddrs as _};
#[cfg(unix)]
use std::os::unix::net::UnixDatagram;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::Thrown;

use crate::shared::lock;
use crate::utils;

/// What `SyslogUdpHandler` writes to: a [`UdpSocket`], or another one in
/// its place (`setSocket()`).
pub trait SyslogSocket: Send + Sync {
    /// `write($line, $header)`.
    fn write(&self, line: &[u8], header: &[u8]) -> Result<(), Thrown>;

    /// `close()`.
    fn close(&self);
}

#[derive(Debug)]
enum Socket {
    Udp(net::UdpSocket),
    #[cfg(unix)]
    Unix(UnixDatagram),
}

/// `UdpSocket`: one datagram per line, the header first, cut to the
/// maximum length.
#[derive(Debug)]
pub struct UdpSocket {
    ip: String,
    port: u16,
    max_length: usize,
    socket: Mutex<Option<Socket>>,
}

impl UdpSocket {
    /// `DATAGRAM_MAX_LENGTH`.
    pub const DATAGRAM_MAX_LENGTH: usize = 65_023;

    /// `new UdpSocket($ip, $port, $maxLength)`: port 514, and
    /// [`Self::DATAGRAM_MAX_LENGTH`] when `None`.
    pub fn new(ip: &str, port: u16, max_length: Option<usize>) -> Self {
        Self {
            ip: ip.to_owned(),
            port,
            max_length: max_length.unwrap_or(Self::DATAGRAM_MAX_LENGTH),
            socket: Mutex::new(None),
        }
    }

    /// The protected `$maxLength`.
    pub const fn max_length(&self) -> usize {
        self.max_length
    }

    /// Only an IPv6 address contains a colon, host names and IPv4
    /// addresses do not.
    fn is_ipv6(&self) -> bool {
        self.ip.contains(':')
    }

    /// `getSocket()`: a UDP socket, or a Unix datagram socket for port
    /// 0.
    fn open_socket(&self) -> Result<Socket, Thrown> {
        let created = if self.port == 0 {
            #[cfg(unix)]
            {
                UnixDatagram::unbound().ok().map(Socket::Unix)
            }
            #[cfg(not(unix))]
            {
                None
            }
        } else {
            let any = if self.is_ipv6() { "::" } else { "0.0.0.0" };
            net::UdpSocket::bind((any, 0)).ok().map(Socket::Udp)
        };
        created.ok_or_else(|| {
            Thrown::new(
                "RuntimeException",
                format!(
                    "The UdpSocket to {}:{} could not be opened via socket_create",
                    self.ip, self.port
                ),
                0,
            )
        })
    }

    /// `send($chunk)`: `socket_sendto()`, whose failure is ignored.
    fn send(&self, chunk: &[u8]) -> Result<(), Thrown> {
        let mut slot = lock(&self.socket);
        if slot.is_none() {
            *slot = Some(self.open_socket()?);
        }
        match slot.as_ref() {
            Some(Socket::Udp(socket)) => {
                // a host name can have addresses of both families
                let address = (self.ip.as_str(), self.port)
                    .to_socket_addrs()
                    .ok()
                    .and_then(|mut all| all.find(|a| a.is_ipv6() == self.is_ipv6()));
                if let Some(address) = address {
                    let _ = socket.send_to(chunk, address);
                }
            }
            #[cfg(unix)]
            Some(Socket::Unix(socket)) => {
                let _ = socket.send_to(chunk, &self.ip);
            }
            None => {}
        }
        drop(slot);
        Ok(())
    }

    /// `assembleMessage($line, $header)`: the header, then the line cut
    /// so that the datagram is at most the maximum length.
    pub fn assemble_message(&self, line: &[u8], header: &[u8]) -> Vec<u8> {
        let chunk_size = self.max_length.saturating_sub(header.len());
        let mut message = header.to_vec();
        message.extend_from_slice(utils::substr(line, 0, Some(chunk_size)));
        message
    }
}

impl SyslogSocket for UdpSocket {
    fn write(&self, line: &[u8], header: &[u8]) -> Result<(), Thrown> {
        self.send(&self.assemble_message(line, header))
    }

    fn close(&self) {
        *lock(&self.socket) = None;
    }
}
