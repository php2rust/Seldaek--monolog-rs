//! `ChromePHPHandler`: sends records to the `ChromeLogger` browser
//! extension in the `X-ChromeLogger-Data` response header.
//!
//! As in PHP, the rows of all instances collect in one process-wide
//! header payload, and the handler sends the whole header again after
//! each record.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/ChromePHPHandler.php

use std::sync::Mutex;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php_regex::Pcre;
use php_value::json::JSON_UNESCAPED_UNICODE;
use php_value::{PhpArray, Thrown, Value};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::web_request::SharedWebRequest;
use crate::formatter::ChromePHPFormatter;
use crate::shared::lock;
use crate::utils::{self, DEFAULT_JSON_FLAGS};
use crate::{
    JsonSerializableDateTimeImmutable, Level, LevelSpec, LogRecord, SharedFormatter, shared,
};

/// The process-wide state: PHP's static properties.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "PHP's independent static flags"
)]
struct State {
    /// `self::$initialized`.
    initialized: bool,
    /// `self::$overflowed`.
    overflowed: bool,
    /// `self::$json['rows']`.
    rows: Vec<Value>,
    /// `self::$json['request_uri']`, once it is set.
    request_uri: Option<String>,
    /// `self::$sendHeaders`.
    send_headers: bool,
}

/// PHP's static properties, shared by all instances.
static STATE: Mutex<State> = Mutex::new(State {
    initialized: false,
    overflowed: false,
    rows: Vec::new(),
    request_uri: None,
    send_headers: true,
});

impl State {
    /// `self::$json`.
    fn json(&self) -> Value {
        let mut json = PhpArray::new();
        json.insert("version", ChromePHPHandler::VERSION.into());
        json.insert(
            "columns",
            Value::Array(PhpArray::list(
                ["label", "log", "backtrace", "type"].map(Value::from),
            )),
        );
        json.insert("rows", Value::Array(PhpArray::list(self.rows.clone())));
        if let Some(request_uri) = &self.request_uri {
            json.insert("request_uri", request_uri.as_str().into());
        }
        Value::Array(json)
    }

    /// `base64_encode(Utils::jsonEncode(self::$json, ..., true))`.
    fn encoded(&self) -> Result<String, Thrown> {
        let json = utils::json_encode(
            &self.json(),
            Some(DEFAULT_JSON_FLAGS & !JSON_UNESCAPED_UNICODE),
            true,
        )?;
        Ok(STANDARD.encode(json))
    }
}

/// `ChromePHPHandler`.
#[derive(Debug)]
pub struct ChromePHPHandler {
    base: AbstractHandler,
    request: SharedWebRequest,
}

impl ChromePHPHandler {
    /// `VERSION`.
    pub const VERSION: &str = "4.0";

    /// `HEADER_NAME`.
    pub const HEADER_NAME: &str = "X-ChromeLogger-Data";

    /// `USER_AGENT_REGEX`.
    pub const USER_AGENT_REGEX: &str =
        r"{\b(?:Chrome/\d+(?:\.\d+)*|HeadlessChrome|Firefox/(?:4[3-9]|[5-9]\d|\d{3,})(?:\.\d)*)\b}";

    /// `new ChromePHPHandler($level, $bubble)`, for `request`.
    pub fn new(
        level: impl Into<LevelSpec>,
        bubble: bool,
        request: SharedWebRequest,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            request,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// Resets the static properties, as the upstream test subclass's
    /// `resetStatic()` does: `initialized`, `overflowed`, `sendHeaders`
    /// and the rows.
    pub fn reset_static() {
        let mut state = lock(&STATE);
        state.initialized = false;
        state.overflowed = false;
        state.send_headers = true;
        state.rows.clear();
    }

    /// `close()`: nothing to close.
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    const fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }

    /// `send()`: sends the header with all rows. When the header grows
    /// past 3 KiB, the last row becomes a warning and the handler sends
    /// nothing more.
    fn send(&self) -> Result<(), Thrown> {
        let mut state = lock(&STATE);
        if state.overflowed || !state.send_headers {
            return Ok(());
        }
        if !state.initialized {
            state.initialized = true;
            state.send_headers = self.headers_accepted()?;
            if !state.send_headers {
                return Ok(());
            }
            state.request_uri = Some(self.request.server("REQUEST_URI").unwrap_or_default());
        }
        let mut data = state.encoded()?;
        if data.len() > 3 * 1024 {
            state.overflowed = true;
            let record = LogRecord::new(
                JsonSerializableDateTimeImmutable::new(true, None),
                "monolog",
                Level::Warning,
                "Incomplete logs, chrome header size limit reached",
                PhpArray::new(),
            );
            let formatted = self.get_formatter()?.format(&record)?;
            if let Some(last) = state.rows.last_mut() {
                *last = formatted;
            }
            data = state.encoded()?;
        }
        let send_headers = state.send_headers;
        drop(state);
        if !data.trim().is_empty() {
            self.send_header(Self::HEADER_NAME, &data, send_headers);
        }
        Ok(())
    }

    /// `sendHeader($header, $content)`.
    fn send_header(&self, header: &str, content: &str, send_headers: bool) {
        if !self.request.headers_sent() && send_headers {
            self.request.header(&format!("{header}: {content}"));
        }
    }

    /// `headersAccepted()`: the user agent is Chrome, or Firefox 43 or
    /// later.
    fn headers_accepted(&self) -> Result<bool, Thrown> {
        let Some(agent) = self.request.server("HTTP_USER_AGENT") else {
            return Ok(false);
        };
        let regex = Pcre::new(Self::USER_AGENT_REGEX.as_bytes())
            .map_err(|error| Thrown::new("RuntimeException", error.to_string(), 0))?;
        Ok(regex.is_match(agent.as_bytes()).unwrap_or(false))
    }
}

impl AbstractProcessingHandler for ChromePHPHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(ChromePHPFormatter))
    }

    /// `handleBatch($records)`: the records this handler takes, processed
    /// and formatted together, then one header.
    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        if !self.request.is_web_request() {
            return Ok(());
        }
        let mut messages = Vec::new();
        for record in records {
            if record.level < self.base.get_level() {
                continue;
            }
            let record = if self.base.has_processors() {
                self.base.process_record(record)?
            } else {
                record
            };
            messages.push(record);
        }
        if !messages.is_empty() {
            let formatted = self.get_formatter()?.format_batch(&messages)?;
            if let Value::Array(formatted) = formatted {
                lock(&STATE).rows.extend(formatted.values().cloned());
            }
            self.send()?;
        }
        Ok(())
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        if !self.request.is_web_request() {
            return Ok(());
        }
        lock(&STATE).rows.push(record.formatted);
        self.send()
    }
}

processing_handler!(ChromePHPHandler, reset = reset_handler);
