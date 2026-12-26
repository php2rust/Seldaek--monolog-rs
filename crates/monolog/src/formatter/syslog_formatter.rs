//! `SyslogFormatter`: records as RFC 5424 syslog lines.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/SyslogFormatter.php

use std::any::Any;
use std::process;

use php2rs_compatibility_tools::value::{Thrown, Value};

use super::{FormatterInterface, LineFormatter};
use crate::{Level, LogRecord};

/// `SYSLOG_FACILITY_USER`.
const SYSLOG_FACILITY_USER: i64 = 1;
/// `FORMAT`.
const FORMAT: &str = "<%extra.priority%>1 %datetime% %extra.hostname% %extra.app-name% %extra.procid% %channel% %extra.structured-data% %level_name%: %message% %context% %extra%\n";
/// `NILVALUE`.
const NILVALUE: &str = "-";

/// `SyslogFormatter`: a `LineFormatter` that writes the RFC 5424 header
/// (priority, host name, application name and process id).
#[derive(Clone)]
pub struct SyslogFormatter {
    line: LineFormatter,
    application_name: String,
    hostname: String,
    procid: i64,
}

impl Default for SyslogFormatter {
    fn default() -> Self {
        Self::new(NILVALUE)
    }
}

impl SyslogFormatter {
    /// `new SyslogFormatter($applicationName)`: `-` (no name) in PHP.
    pub fn new(application_name: &str) -> Self {
        let mut line = LineFormatter::new(Some(FORMAT), Some("Y-m-d\\TH:i:s.uP"));
        // a raw line break would let a message start what line-based
        // consumers read as a second record
        line.ignore_empty_context_and_extra(true);
        Self {
            line,
            application_name: application_name.to_owned(),
            hostname: gethostname::gethostname().to_string_lossy().into_owned(),
            procid: i64::from(process::id()),
        }
    }

    /// The `LineFormatter` settings, such as `includeStacktraces()`, which
    /// also allows line breaks.
    pub const fn line_mut(&mut self) -> &mut LineFormatter {
        &mut self.line
    }

    /// `format($record)` as a string.
    pub fn format_line(&self, record: &LogRecord) -> Result<String, Thrown> {
        let mut record = record.clone();
        self.format_extra(&mut record);
        self.line.format_line(&record)
    }

    /// `formatExtra($record)`: the syslog header fields as extra data.
    fn format_extra(&self, record: &mut LogRecord) {
        let extra = &mut record.extra;
        extra.insert("app-name", self.application_name.as_str().into());
        extra.insert("hostname", self.hostname.as_str().into());
        extra.insert("procid", self.procid.into());
        extra.insert("priority", Self::calculate_priority(record.level).into());
        extra.insert("structured-data", NILVALUE.into());
    }

    /// `calculatePriority($level)`.
    const fn calculate_priority(level: Level) -> i64 {
        (SYSLOG_FACILITY_USER * 8) + level.to_rfc5424_level()
    }
}

impl FormatterInterface for SyslogFormatter {
    /// As its parent class, `LineFormatter`.
    fn as_any(&self) -> Option<&dyn Any> {
        Some(&self.line)
    }

    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_line(record).map(Value::from)
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut message = String::new();
        for record in records {
            message.push_str(&self.format_line(record)?);
        }
        Ok(message.into())
    }
}
