//! `SyslogUdpHandler`: sends records to a syslog server over UDP, one
//! datagram per line, with an RFC 3164 or RFC 5424 header.
//!
//! PHP needs the `sockets` extension; here the standard library's
//! sockets do the work.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/SyslogUdpHandler.php

#[expect(
    clippy::disallowed_types,
    reason = "a PHP socket object is a handle: setSocket() and the caller hold the same one"
)]
use std::sync::Arc;
use std::sync::Mutex;
use std::{fmt, process};

use php2rs_compatibility_tools::value::{Thrown, Value, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::abstract_syslog_handler::{
    Facility, LOG_USER, default_formatter, resolve_facility, to_syslog_priority,
};
use super::syslog_udp::{SyslogSocket, UdpSocket};
use crate::shared::lock;
use crate::{JsonSerializableDateTimeImmutable, Level, LevelSpec, LogRecord, SharedFormatter};

/// The socket, shared as PHP shares the object.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP socket object is a handle: setSocket() and the caller hold the same one"
)]
pub type SharedSyslogSocket = Arc<dyn SyslogSocket>;

/// The constructor arguments after `$host`, with PHP's defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyslogUdpOptions {
    /// `$port`: 514.
    pub port: u16,
    /// `$facility`: `LOG_USER`.
    pub facility: Facility,
    /// `$level`: debug.
    pub level: LevelSpec,
    /// `$bubble`: true.
    pub bubble: bool,
    /// `$ident`: `php`.
    pub ident: String,
    /// `$rfc`: [`SyslogUdpHandler::RFC5424`].
    pub rfc: i64,
    /// `$maxLength`: the socket's default when `None`.
    pub max_length: Option<usize>,
}

impl Default for SyslogUdpOptions {
    fn default() -> Self {
        Self {
            port: 514,
            facility: Facility::Value(LOG_USER),
            level: LevelSpec::Level(Level::Debug),
            bubble: true,
            ident: "php".to_owned(),
            rfc: SyslogUdpHandler::RFC5424,
            max_length: None,
        }
    }
}

/// `SyslogUdpHandler`: sends records to a syslog server over UDP, one datagram
/// per line, with an RFC 3164 or RFC 5424 header.
pub struct SyslogUdpHandler {
    base: AbstractHandler,
    facility: i64,
    ident: String,
    rfc: i64,
    socket: Mutex<SharedSyslogSocket>,
    /// The `UdpSocket` the constructor made, for its settings.
    #[expect(
        clippy::disallowed_types,
        reason = "the handler and its socket slot hold the same UdpSocket"
    )]
    own_socket: Arc<UdpSocket>,
}

impl fmt::Debug for SyslogUdpHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyslogUdpHandler")
            .field("facility", &self.facility)
            .field("ident", &self.ident)
            .field("rfc", &self.rfc)
            .finish_non_exhaustive()
    }
}

impl SyslogUdpHandler {
    /// `RFC3164`.
    pub const RFC3164: i64 = 0;
    /// `RFC5424`.
    pub const RFC5424: i64 = 1;
    /// `RFC5424e`.
    pub const RFC5424E: i64 = 2;

    /// `new SyslogUdpHandler($host, ...)`. An unknown facility is an
    /// `UnexpectedValueException`.
    #[expect(
        clippy::disallowed_types,
        reason = "the handler and its socket slot hold the same UdpSocket"
    )]
    pub fn new(host: &str, options: SyslogUdpOptions) -> Result<Self, Thrown> {
        let base = AbstractHandler::new(options.level, options.bubble)?;
        let facility = resolve_facility(options.facility)?;
        let own_socket = Arc::new(UdpSocket::new(host, options.port, options.max_length));
        Ok(Self {
            base,
            facility,
            ident: options.ident,
            rfc: options.rfc,
            socket: Mutex::new(own_socket.clone()),
            own_socket,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// The `UdpSocket` the constructor made (the protected `$socket`
    /// before any `setSocket()`).
    pub fn udp_socket(&self) -> &UdpSocket {
        &self.own_socket
    }

    /// `setSocket($socket)`.
    pub fn set_socket(&self, socket: SharedSyslogSocket) -> &Self {
        *lock(&self.socket) = socket;
        self
    }

    /// `close()`.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "every handler's close() returns Result for the shared handler macro"
    )]
    pub fn close(&self) -> Result<(), Thrown> {
        lock(&self.socket).close();
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }

    /// `splitMessageIntoLines($message)`: an array is joined with
    /// newlines; the lines are what is between the newlines, without the
    /// empty ones.
    fn split_message_into_lines(message: &Value) -> Result<Vec<Vec<u8>>, Thrown> {
        let message = match message {
            Value::Array(array) => {
                let mut parts = Vec::with_capacity(array.len());
                for value in array.values() {
                    parts.push(ops::to_string(value)?.as_bytes().to_vec());
                }
                parts.join(&b'\n')
            }
            other => ops::to_string(other)?.as_bytes().to_vec(),
        };
        Ok(message
            .split(|&b| b == b'\n')
            .filter(|line| !line.is_empty())
            .map(<[u8]>::to_vec)
            .collect())
    }

    /// `makeCommonSyslogHeader($severity, $datetime)`.
    pub fn make_common_syslog_header(
        &self,
        severity: i64,
        datetime: &JsonSerializableDateTimeImmutable,
    ) -> String {
        let priority = severity + self.facility;
        let pid = process::id();
        let hostname = gethostname::gethostname().to_string_lossy().into_owned();
        if self.rfc == Self::RFC3164 {
            // RFC 3164 timestamps have no zone and receivers read them as
            // local time, so they follow the record's time zone. A day
            // below 10 is padded with a space, not a zero.
            let mut date = datetime.format("M d H:i:s");
            if date[4..].starts_with('0') {
                date.replace_range(4..5, " ");
            }
            return format!("<{priority}>{date} {hostname} {}[{pid}]: ", self.ident);
        }
        let format = if self.rfc == Self::RFC5424E {
            "Y-m-d\\TH:i:s.vP"
        } else {
            "Y-m-d\\TH:i:sP"
        };
        let date = datetime.format(format);
        format!("<{priority}>1 {date} {hostname} {} {pid} - - ", self.ident)
    }
}

impl AbstractProcessingHandler for SyslogUdpHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(default_formatter())
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let lines = Self::split_message_into_lines(&record.formatted)?;
        let header =
            self.make_common_syslog_header(to_syslog_priority(record.level), &record.datetime);
        let socket = lock(&self.socket).clone();
        for line in lines {
            socket.write(&line, header.as_bytes())?;
        }
        Ok(())
    }
}

processing_handler!(SyslogUdpHandler, reset = reset_handler);
