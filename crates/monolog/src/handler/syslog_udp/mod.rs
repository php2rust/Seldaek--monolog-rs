//! `Monolog\Handler\SyslogUdp`: the socket of `SyslogUdpHandler`.
//!
//! Upstream: none

mod udp_socket;

pub use self::udp_socket::{SyslogSocket, UdpSocket};
