//! `LogmaticFormatter`: JSON for Logmatic, with `hostname`, `appname`
//! and `@marker` fields.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/LogmaticFormatter.php

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::json_formatter::JsonRecord;
use super::json_subclass::json_subclass;
use super::{BatchMode, JsonFormatter};
use crate::LogRecord;

/// `LogmaticFormatter`: a `JsonFormatter` that adds the host name, the
/// application name and the `@marker` field that Logmatic indexes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LogmaticFormatter {
    json: JsonFormatter,
    hostname: String,
    app_name: String,
}

impl LogmaticFormatter {
    /// `MARKERS`.
    pub const MARKERS: [&str; 2] = ["sourcecode", "php"];

    /// `new LogmaticFormatter($batchMode, $appendNewline)`.
    pub fn new(batch_mode: BatchMode, append_newline: bool) -> Self {
        Self {
            json: JsonFormatter::new(batch_mode, append_newline),
            ..Self::default()
        }
    }

    /// The `JsonFormatter` settings.
    pub const fn json_formatter(&self) -> &JsonFormatter {
        &self.json
    }

    /// The `JsonFormatter` settings, to change them.
    pub const fn json_formatter_mut(&mut self) -> &mut JsonFormatter {
        &mut self.json
    }

    /// `setHostname($hostname)`.
    pub fn set_hostname(&mut self, hostname: &str) -> &mut Self {
        hostname.clone_into(&mut self.hostname);
        self
    }

    /// `setAppName($appName)`.
    pub fn set_app_name(&mut self, app_name: &str) -> &mut Self {
        app_name.clone_into(&mut self.app_name);
        self
    }
}

impl JsonRecord for LogmaticFormatter {
    fn json(&self) -> &JsonFormatter {
        &self.json
    }

    /// Adds `hostname` and `appname` when they are set, and `@marker`.
    fn normalize_json(&self, record: &LogRecord) -> Result<PhpArray, Thrown> {
        let mut normalized = self.json.normalize_json_record(record)?;
        if !self.hostname.is_empty() {
            normalized.insert("hostname", self.hostname.as_str().into());
        }
        if !self.app_name.is_empty() {
            normalized.insert("appname", self.app_name.as_str().into());
        }
        normalized.insert(
            "@marker",
            Value::Array(PhpArray::list(Self::MARKERS.map(Value::from))),
        );
        Ok(normalized)
    }
}

json_subclass!(LogmaticFormatter);
