//! `SyslogHandler`: writes records to the system log.
//!
//! PHP calls `openlog()` and `syslog()`. Here the message goes, as the C
//! library's `syslog()` sends it, to the `/dev/log` socket:
//! `<priority>Mmm dd hh:mm:ss ident[pid]: message`. With `LOG_PERROR` it
//! also goes to the standard error. There is no system log on Windows;
//! records are dropped there, as a failed `syslog()` is ignored.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/SyslogHandler.php

use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::net::UnixDatagram;
use std::process;

use php2rs_compatibility_tools::date;
use php2rs_compatibility_tools::value::{Thrown, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::abstract_syslog_handler::{
    Facility, LOG_USER, default_formatter, resolve_facility, to_syslog_priority,
};
use crate::{LevelSpec, LogRecord, SharedFormatter};

/// `LOG_PID`: the process id after the ident.
pub const LOG_PID: i64 = 1;
/// `LOG_CONS`.
pub const LOG_CONS: i64 = 2;
/// `LOG_ODELAY`.
pub const LOG_ODELAY: i64 = 4;
/// `LOG_NDELAY`.
pub const LOG_NDELAY: i64 = 8;
/// `LOG_NOWAIT`.
pub const LOG_NOWAIT: i64 = 16;
/// `LOG_PERROR`: also to the standard error.
pub const LOG_PERROR: i64 = 32;

/// `SyslogHandler`: writes records to the system log.
#[derive(Debug)]
pub struct SyslogHandler {
    base: AbstractHandler,
    facility: i64,
    ident: String,
    logopts: i64,
}

impl SyslogHandler {
    /// `new SyslogHandler($ident)`: `LOG_USER`, debug, bubbling,
    /// `LOG_PID`.
    pub fn new(ident: &str) -> Result<Self, Thrown> {
        Self::with_options(ident, LOG_USER, crate::Level::Debug, true, LOG_PID)
    }

    /// `new SyslogHandler($ident, $facility, $level, $bubble,
    /// $logopts)`. An unknown facility is an `UnexpectedValueException`.
    pub fn with_options(
        ident: &str,
        facility: impl Into<Facility>,
        level: impl Into<LevelSpec>,
        bubble: bool,
        logopts: i64,
    ) -> Result<Self, Thrown> {
        let base = AbstractHandler::new(level, bubble)?;
        Ok(Self {
            base,
            facility: resolve_facility(facility.into())?,
            ident: ident.to_owned(),
            logopts,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `close()`: `closelog()`; each write opens its own socket here.
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    pub const fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }

    /// `syslog($priority, $message)` after `openlog()`.
    fn syslog(&self, priority: i64, message: &[u8]) {
        let mut tag = self.ident.clone();
        if self.logopts & LOG_PID != 0 {
            tag = format!("{tag}[{}]", process::id());
        }
        if self.logopts & LOG_PERROR != 0 {
            let mut stderr = io::stderr().lock();
            let _ = stderr.write_all(format!("{tag}: ").as_bytes());
            let _ = stderr.write_all(message);
            let _ = stderr.write_all(b"\n");
        }
        #[cfg(unix)]
        {
            let date = date::DateTimeImmutable::now().format("M j H:i:s");
            let mut datagram =
                format!("<{}>{date:>15} {tag}: ", priority | self.facility).into_bytes();
            datagram.extend_from_slice(message);
            if let Ok(socket) = UnixDatagram::unbound() {
                let _ = socket.send_to(&datagram, "/dev/log");
            }
        }
        #[cfg(not(unix))]
        {
            let _ = (priority, message);
        }
    }
}

impl AbstractProcessingHandler for SyslogHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(default_formatter())
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let message = ops::to_string(&record.formatted)?;
        self.syslog(to_syslog_priority(record.level), message.as_bytes());
        Ok(())
    }
}

processing_handler!(SyslogHandler, reset = reset_handler);
