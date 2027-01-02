//! `WebProcessor`: adds request data from the server variables (the URL,
//! the client IP, the HTTP method, ...) to `extra`.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/WebProcessor.php

use std::env;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};

use super::ProcessorInterface;
use crate::LogRecord;

/// Where a [`WebProcessor`] reads the server variables.
#[derive(Debug, Clone, Default)]
pub enum ServerData {
    /// `$_SERVER`, by reference: read when each record is processed. A
    /// Rust program has no request, so these are the process's
    /// environment variables, as `$_SERVER` holds them in PHP's CLI.
    #[default]
    Globals,
    /// An array (or `ArrayAccess`) given to the constructor.
    Array(PhpArray),
}

impl ServerData {
    /// `$this->serverData[$name] ?? null`.
    fn get(&self, name: &[u8]) -> Value {
        match self {
            Self::Globals => str::from_utf8(name)
                .ok()
                .and_then(env::var_os)
                .map_or(Value::Null, |value| {
                    Value::from(value.to_string_lossy().into_owned())
                }),
            Self::Array(array) => array
                .get(&Key::from_bytes(name))
                .cloned()
                .unwrap_or(Value::Null),
        }
    }

    /// `isset($this->serverData[$name])`.
    fn isset(&self, name: &[u8]) -> bool {
        !self.get(name).is_null()
    }
}

/// `new WebProcessor($serverData, $extraFields)`: adds request data from the
/// server variables (the URL, the client IP, the HTTP method, ...) to `extra`.
#[derive(Debug, Clone)]
pub struct WebProcessor {
    server_data: ServerData,
    /// `$extraFields`: extra field name, then server variable name.
    extra_fields: Vec<(PhpString, PhpString)>,
}

impl Default for WebProcessor {
    fn default() -> Self {
        Self::new(ServerData::Globals, None)
    }
}

impl WebProcessor {
    /// `new WebProcessor($serverData, $extraFields)`. `extra_fields` is a
    /// list of the default fields to keep (`['url', 'ip']`), or a map of
    /// extra field names to server variable names, which replaces the
    /// defaults. `None` keeps `url`, `ip`, `http_method`, `server`,
    /// `referrer` and, when the server has a `UNIQUE_ID`, `unique_id`.
    pub fn new(server_data: ServerData, extra_fields: Option<PhpArray>) -> Self {
        let has_unique_id = server_data.isset(b"UNIQUE_ID");
        let unique_id = has_unique_id.then_some(("unique_id", "UNIQUE_ID"));
        let fields = [
            ("url", "REQUEST_URI"),
            ("ip", "REMOTE_ADDR"),
            ("http_method", "REQUEST_METHOD"),
            ("server", "SERVER_NAME"),
            ("referrer", "HTTP_REFERER"),
            ("user_agent", "HTTP_USER_AGENT"),
        ]
        .into_iter()
        .chain(unique_id)
        .map(|(extra, server)| (PhpString::from(extra), PhpString::from(server)));
        let mut default_enabled = vec!["url", "ip", "http_method", "server", "referrer"];
        if has_unique_id {
            default_enabled.push("unique_id");
        }
        let extra_fields = extra_fields
            .unwrap_or_else(|| PhpArray::list(default_enabled.into_iter().map(Value::from)));
        let is_list = extra_fields
            .get(&Key::Int(0))
            .is_some_and(|value| !value.is_null());
        let fields = if is_list {
            fields
                .filter(|(name, _)| {
                    extra_fields.values().any(|value| match value {
                        Value::String(field) => field == name,
                        _ => false,
                    })
                })
                .collect()
        } else {
            extra_fields
                .iter()
                .map(|(extra, server)| {
                    (
                        PhpString::from(extra.bytes().into_owned()),
                        server.to_php_string_or_stringable().unwrap_or_default(),
                    )
                })
                .collect()
        };
        Self {
            server_data,
            extra_fields: fields,
        }
    }

    /// `addExtraField($extraName, $serverName)`.
    pub fn add_extra_field(&mut self, extra_name: &str, server_name: &str) -> &mut Self {
        let server_name = PhpString::from(server_name);
        if let Some(field) = self
            .extra_fields
            .iter_mut()
            .find(|(name, _)| name.as_bytes() == extra_name.as_bytes())
        {
            field.1 = server_name;
        } else {
            self.extra_fields.push((extra_name.into(), server_name));
        }
        self
    }
}

impl ProcessorInterface for WebProcessor {
    fn process(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        // No request data (CLI or wonky SAPIs).
        if !self.server_data.isset(b"REQUEST_URI") {
            return Ok(record);
        }
        for (extra_name, server_name) in &self.extra_fields {
            record.extra.insert(
                Key::from_bytes(extra_name.as_bytes()),
                self.server_data.get(server_name.as_bytes()),
            );
        }
        Ok(record)
    }
}
