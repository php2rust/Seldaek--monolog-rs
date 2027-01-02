//! `FirePHPHandler`: sends records to the `FirePHP` browser extension in
//! Wildfire `X-Wf-*` response headers.
//!
//! As in PHP, all instances number their headers in one sequence. A PHP
//! static lives for one request, so the message index and the init state
//! are thread-local: a server that handles a request on one thread keeps
//! parallel visitors apart.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/FirePHPHandler.php

use std::cell::Cell;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Thrown, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::web_request::SharedWebRequest;
use crate::formatter::WildfireFormatter;
use crate::{LevelSpec, LogRecord, SharedFormatter, shared};

/// The state of the thread: PHP's static properties.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "PHP's independent static flags"
)]
struct State {
    /// `self::$initialized`.
    initialized: bool,
    /// `self::$messageIndex`.
    message_index: u64,
    /// `self::$sendHeaders`.
    send_headers: bool,
}

impl State {
    /// The values PHP's static properties start with.
    const fn new() -> Self {
        Self {
            initialized: false,
            message_index: 1,
            send_headers: true,
        }
    }
}

thread_local! {
    /// PHP's static properties, shared by all instances.
    static STATE: Cell<State> = const { Cell::new(State::new()) };
}

/// `FirePHPHandler`: sends records to the `FirePHP` browser extension in
/// Wildfire `X-Wf-*` response headers.
#[derive(Debug)]
pub struct FirePHPHandler {
    base: AbstractHandler,
    request: SharedWebRequest,
}

impl FirePHPHandler {
    /// `PROTOCOL_URI`: the Wildfire protocol.
    pub const PROTOCOL_URI: &str = "http://meta.wildfirehq.org/Protocol/JsonStream/0.2";

    /// `STRUCTURE_URI`: the `FirePHP` structure.
    pub const STRUCTURE_URI: &str =
        "http://meta.firephp.org/Wildfire/Structure/FirePHP/FirebugConsole/0.1";

    /// `PLUGIN_URI`: the `FirePHP` plugin.
    pub const PLUGIN_URI: &str =
        "http://meta.firephp.org/Wildfire/Plugin/FirePHP/Library-FirePHPCore/0.3";

    /// `HEADER_PREFIX`.
    pub const HEADER_PREFIX: &str = "X-Wf";

    /// `new FirePHPHandler($level, $bubble)`, for `request`.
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
    /// `resetStatic()` does.
    pub fn reset_static() {
        STATE.set(State::new());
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

    /// `createHeader($meta, $message)`: the header name from the prefix
    /// and the meta parts.
    pub fn create_header(meta: &[&str], message: &str) -> (String, String) {
        (
            format!("{}-{}", Self::HEADER_PREFIX, meta.join("-")),
            message.to_owned(),
        )
    }

    /// `getInitHeaders()`: the headers Wildfire needs before any message.
    pub fn get_init_headers() -> [(String, String); 3] {
        [
            Self::create_header(&["Protocol", "1"], Self::PROTOCOL_URI),
            Self::create_header(&["1", "Structure", "1"], Self::STRUCTURE_URI),
            Self::create_header(&["1", "Plugin", "1"], Self::PLUGIN_URI),
        ]
    }

    /// `sendHeader($header, $content)`.
    fn send_header(&self, header: &str, content: &str) {
        if !self.request.headers_sent() && STATE.get().send_headers {
            self.request.header(&format!("{header}: {content}"));
        }
    }

    /// `headersAccepted()`: a `FirePHP` user agent, or the
    /// `X-FirePHP-Version` request header.
    fn headers_accepted(&self) -> Result<bool, Thrown> {
        if let Some(agent) = self.request.server("HTTP_USER_AGENT") {
            let regex = Pcre::new(br"{\bFirePHP/\d+\.\d+\b}")
                .map_err(|error| Thrown::new("RuntimeException", error.to_string(), 0))?;
            if regex.is_match(agent.as_bytes()).unwrap_or(false) {
                return Ok(true);
            }
        }
        Ok(self.request.server("HTTP_X_FIREPHP_VERSION").is_some())
    }
}

impl AbstractProcessingHandler for FirePHPHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(WildfireFormatter::default()))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let mut headers = Vec::new();
        {
            let mut state = STATE.get();
            if !state.send_headers || !self.request.is_web_request() {
                return Ok(());
            }
            // WildFire-specific headers must be sent prior to any messages
            if !state.initialized {
                state.initialized = true;
                state.send_headers = self.headers_accepted()?;
                STATE.set(state);
                if !state.send_headers {
                    return Ok(());
                }
                headers.extend(Self::get_init_headers());
            }
            // createRecordHeader($record): Wildfire is extensible to
            // support multiple protocols & plugins in a single request,
            // but we're not taking advantage of that (yet), so we're using
            // "1" for simplicity's sake.
            let index = state.message_index.to_string();
            state.message_index += 1;
            STATE.set(state);
            let formatted = ops::to_string(&record.formatted)?;
            let formatted = String::from_utf8_lossy(formatted.as_bytes());
            let header = Self::create_header(&["1", "1", "1", &index], &formatted);
            if !header
                .1
                .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
                .is_empty()
            {
                headers.push(header);
            }
        }
        for (header, content) in headers {
            self.send_header(&header, &content);
        }
        Ok(())
    }
}

processing_handler!(FirePHPHandler, reset = reset_handler);
