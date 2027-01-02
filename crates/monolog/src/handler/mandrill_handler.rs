//! `MandrillHandler`: sends records by mail with Mandrill's
//! `messages/send-raw` API.
//!
//! PHP builds the mail with `SwiftMailer`'s `Swift_Message`, which has no
//! Rust port (`SwiftMailer` is no longer maintained). The message here is
//! an [`Email`] (a lettre message builder, as for the
//! `SymfonyMailerHandler`), and `raw_message` is lettre's text of it, so
//! its headers and MIME layout are lettre's, not `SwiftMailer`'s.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/MandrillHandler.php

use std::fmt;
use std::time::SystemTime;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, url};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::curl::{self, CurlRequest, SharedCurlClient, UreqClient};
use super::mail_handler::{self, MailHandler};
use super::symfony_mailer_handler::Email;
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, shared};

/// The `$message` argument: a message, or a callable that returns one
/// (or something else, PHP's non-`Swift_Message` value, as `None`).
pub enum MandrillMessage {
    /// A message.
    Message(Email),
    /// A callable that makes the message.
    Factory(Box<dyn FnOnce() -> Option<Email>>),
}

impl fmt::Debug for MandrillMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(email) => f.debug_tuple("Message").field(email).finish(),
            Self::Factory(_) => f.write_str("Factory"),
        }
    }
}

impl From<Email> for MandrillMessage {
    fn from(email: Email) -> Self {
        Self::Message(email)
    }
}

/// `new MandrillHandler($apiKey, $message, $level, $bubble)`: sends records by
/// mail with Mandrill's `messages/send-raw` API.
#[derive(Debug)]
pub struct MandrillHandler {
    base: AbstractHandler,
    message: Email,
    api_key: String,
    client: SharedCurlClient,
}

impl MandrillHandler {
    /// `new MandrillHandler($apiKey, $message)`: level `Error`.
    pub fn new(api_key: &str, message: impl Into<MandrillMessage>) -> Result<Self, Thrown> {
        Self::with_level(api_key, message, Level::Error, true)
    }

    /// `new MandrillHandler($apiKey, $message, $level, $bubble)`: an
    /// `InvalidArgumentException` when the callable gives no message.
    pub fn with_level(
        api_key: &str,
        message: impl Into<MandrillMessage>,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Self::with_client(
            api_key,
            message,
            level,
            bubble,
            shared(UreqClient::default()),
        )
    }

    /// [`Self::with_level`] with the client that sends the requests.
    pub fn with_client(
        api_key: &str,
        message: impl Into<MandrillMessage>,
        level: impl Into<LevelSpec>,
        bubble: bool,
        client: SharedCurlClient,
    ) -> Result<Self, Thrown> {
        let base = AbstractHandler::new(level, bubble)?;
        let message = match message.into() {
            MandrillMessage::Message(email) => Some(email),
            MandrillMessage::Factory(factory) => factory(),
        };
        let Some(message) = message else {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "You must provide either a Swift_Message instance or a callable returning it",
                0,
            ));
        };
        Ok(Self {
            base,
            message,
            api_key: api_key.to_owned(),
            client,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// The message template.
    pub const fn message(&self) -> &Email {
        &self.message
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
}

impl MailHandler for MandrillHandler {
    /// `send($content, $records)`: a copy of the message with the content
    /// (HTML or text) and the current date, posted raw.
    fn send(&self, content: &[u8], _records: &[LogRecord]) -> Result<(), Thrown> {
        let message = self.message.clone();
        let message = if mail_handler::is_html_body(self, content)? {
            message.html(content)
        } else {
            message.text(content)
        };
        let message = message.date(SystemTime::now()).to_message()?;

        let mut fields = PhpArray::new();
        fields.insert("key", self.api_key.as_str().into());
        fields.insert("raw_message", Value::string(message.formatted()));
        fields.insert("async", false.into());
        let request = CurlRequest {
            url: "https://mandrillapp.com/api/1.0/messages/send-raw.json".to_owned(),
            headers: Vec::new(),
            post_fields: url::http_build_query(&fields, b"&").unwrap_or_default(),
        };
        curl::execute(self.client.as_ref(), &request, 5)?;
        Ok(())
    }
}

impl AbstractProcessingHandler for MandrillHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        mail_handler::default_formatter()
    }

    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        mail_handler::handle_batch(self, records)
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        mail_handler::write(self, record)
    }
}

processing_handler!(MandrillHandler, reset = reset_handler);
