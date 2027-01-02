//! `SendGridHandler`: sends records by mail with `SendGrid`'s v3 mail send
//! API.
//!
//! PHP checks that the curl extension is loaded; the requests here go
//! through a [`CurlClient`], so there is nothing to check.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/SendGridHandler.php
//!
//! [`CurlClient`]: super::curl::CurlClient

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::curl::{self, CurlRequest, SharedCurlClient, UreqClient};
use super::mail_handler::{self, MailHandler};
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, shared, utils};

/// `$level`, `$bubble` and `$apiHost` of `new SendGridHandler(...)`.
#[derive(Debug, Clone)]
pub struct SendGridOptions {
    /// `$level`: error.
    pub level: LevelSpec,
    /// `$bubble`: true.
    pub bubble: bool,
    /// `$apiHost`: `api.sendgrid.com`.
    pub api_host: String,
}

impl Default for SendGridOptions {
    fn default() -> Self {
        Self {
            level: LevelSpec::Level(Level::Error),
            bubble: true,
            api_host: "api.sendgrid.com".to_owned(),
        }
    }
}

/// `new SendGridHandler($apiUser, $apiKey, $from, $to, $subject, ...)`: sends
/// records by mail with `SendGrid`'s v3 mail send API.
#[derive(Debug)]
pub struct SendGridHandler {
    base: AbstractHandler,
    api_user: String,
    api_key: String,
    from: String,
    to: Vec<String>,
    subject: String,
    api_host: String,
    client: SharedCurlClient,
}

impl SendGridHandler {
    /// `new SendGridHandler($apiUser, $apiKey, $from, $to, $subject,
    /// ...)`. `$to` is one address or several; the API user is no longer
    /// sent, as in PHP.
    pub fn new(
        api_user: Option<&str>,
        api_key: &str,
        from: &str,
        to: &[&str],
        subject: &str,
        options: SendGridOptions,
    ) -> Result<Self, Thrown> {
        Self::with_client(
            api_user,
            api_key,
            (from, to, subject),
            options,
            shared(UreqClient::default()),
        )
    }

    /// [`Self::new`] with the client that sends the requests; `mail` is
    /// `($from, $to, $subject)`.
    pub fn with_client(
        api_user: Option<&str>,
        api_key: &str,
        mail: (&str, &[&str], &str),
        options: SendGridOptions,
        client: SharedCurlClient,
    ) -> Result<Self, Thrown> {
        let (from, to, subject) = mail;
        Ok(Self {
            base: AbstractHandler::new(options.level, options.bubble)?,
            api_user: api_user.unwrap_or_default().to_owned(),
            api_key: api_key.to_owned(),
            from: from.to_owned(),
            to: to.iter().map(|&to| to.to_owned()).collect(),
            subject: subject.to_owned(),
            api_host: options.api_host,
            client,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `$apiUser` (deprecated in PHP: not sent).
    pub fn api_user(&self) -> &str {
        &self.api_user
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

/// `[$key => $value]`.
fn single(key: &str, value: Value) -> Value {
    let mut array = PhpArray::new();
    array.insert(key, value);
    Value::Array(array)
}

impl MailHandler for SendGridHandler {
    /// `send($content, $records)`: one request with every recipient.
    fn send(&self, content: &[u8], _records: &[LogRecord]) -> Result<(), Thrown> {
        let personalizations = PhpArray::list(self.to.iter().map(|recipient| {
            single(
                "to",
                Value::Array(PhpArray::list([single("email", recipient.as_str().into())])),
            )
        }));
        let content_type = if mail_handler::is_html_body(self, content)? {
            "text/html"
        } else {
            "text/plain"
        };
        let mut part = PhpArray::new();
        part.insert("type", content_type.into());
        part.insert("value", Value::string(content));

        let mut body = PhpArray::new();
        body.insert("personalizations", Value::Array(personalizations));
        body.insert("from", single("email", self.from.as_str().into()));
        body.insert("subject", self.subject.as_str().into());
        body.insert(
            "content",
            Value::Array(PhpArray::list([Value::Array(part)])),
        );

        let request = CurlRequest {
            url: format!("https://{}/v3/mail/send", self.api_host),
            headers: vec![
                "Content-Type: application/json".to_owned(),
                format!("Authorization: Bearer {}", self.api_key),
            ],
            post_fields: utils::json_encode(&Value::Array(body), None, false)?.into_bytes(),
        };
        curl::execute(self.client.as_ref(), &request, 2)?;
        Ok(())
    }
}

impl AbstractProcessingHandler for SendGridHandler {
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

processing_handler!(SendGridHandler, reset = reset_handler);
