//! `SymfonyMailerHandler`: sends records by a mailer, from an email
//! template or a callback that builds the email.
//!
//! symfony/mailer and symfony/mime have no Rust port yet, so the email
//! is built with `lettre`: an [`Email`] is a lettre `MessageBuilder`
//! with the subject, body and date that the handler sets, and
//! [`MailerInterface`] stands for Symfony's `MailerInterface` and
//! `TransportInterface`. [`LettreMailer`] sends with any lettre
//! transport. lettre writes bodies as UTF-8, so the template's text and
//! HTML charsets are not kept.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/SymfonyMailerHandler.php

use std::fmt;
#[expect(
    clippy::disallowed_types,
    reason = "a PHP callable is a handle: copies of the handler share it"
)]
use std::sync::Arc;
use std::time::SystemTime;

use lettre::message::{MessageBuilder, SinglePart};
use lettre::{Message, Transport};
use php2rs_compatibility_tools::value::{Thrown, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::mail_handler::{self, MailHandler};
use crate::formatter::{FormatterInterface, LineFormatter};
use crate::{Level, LevelSpec, LogRecord, SharedFormatter};

/// The body of an [`Email`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmailBody {
    /// `text($body)`.
    Text(Vec<u8>),
    /// `html($body)`.
    Html(Vec<u8>),
}

/// Symfony's `Email`: the headers the caller sets on a lettre builder,
/// and the subject, body and date.
#[derive(Debug, Clone)]
pub struct Email {
    builder: MessageBuilder,
    subject: Option<String>,
    body: Option<EmailBody>,
    date: Option<SystemTime>,
}

impl Default for Email {
    fn default() -> Self {
        Self::new(Message::builder())
    }
}

impl Email {
    /// An email with the headers of `builder` (from, to and others).
    #[must_use]
    pub const fn new(builder: MessageBuilder) -> Self {
        Self {
            builder,
            subject: None,
            body: None,
            date: None,
        }
    }

    /// `subject($subject)`.
    #[must_use]
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// `getSubject()`.
    pub fn get_subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    /// `text($body)`.
    #[must_use]
    pub fn text(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = Some(EmailBody::Text(body.into()));
        self
    }

    /// `html($body)`.
    #[must_use]
    pub fn html(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = Some(EmailBody::Html(body.into()));
        self
    }

    /// The text or HTML body.
    pub const fn get_body(&self) -> Option<&EmailBody> {
        self.body.as_ref()
    }

    /// `date($dateTime)`.
    #[must_use]
    pub const fn date(mut self, date: SystemTime) -> Self {
        self.date = Some(date);
        self
    }

    /// `getDate()`.
    pub const fn get_date(&self) -> Option<SystemTime> {
        self.date
    }

    /// The lettre message. Fails as lettre does, say without a sender.
    pub fn to_message(&self) -> Result<Message, Thrown> {
        let mut builder = self.builder.clone();
        if let Some(subject) = &self.subject {
            builder = builder.subject(subject);
        }
        if let Some(date) = self.date {
            builder = builder.date(date);
        }
        let part = match &self.body {
            Some(EmailBody::Html(body)) => SinglePart::html(body.clone()),
            Some(EmailBody::Text(body)) => SinglePart::plain(body.clone()),
            None => SinglePart::plain(Vec::new()),
        };
        builder
            .singlepart(part)
            .map_err(|error| Thrown::new("LogicException", error.to_string(), 0))
    }
}

/// Symfony's `MailerInterface` (or `TransportInterface`): sends an
/// email.
pub trait MailerInterface: Send + Sync {
    /// `send($message)`.
    fn send(&self, email: Email) -> Result<(), Thrown>;
}

/// A [`MailerInterface`] that sends with a lettre transport.
#[derive(Debug)]
pub struct LettreMailer<T>(pub T);

impl<T> MailerInterface for LettreMailer<T>
where
    T: Transport + Send + Sync,
    T::Error: fmt::Display,
{
    fn send(&self, email: Email) -> Result<(), Thrown> {
        self.0
            .send(&email.to_message()?)
            .map(|_| ())
            .map_err(|error| Thrown::new("RuntimeException", error.to_string(), 0))
    }
}

/// A shared [`MailerInterface`].
#[expect(
    clippy::disallowed_types,
    reason = "a PHP object is a handle: the handler and its caller hold the same one"
)]
pub type SharedMailer = Arc<dyn MailerInterface>;

/// A callback that builds the email for the content and the records.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP callable is a handle: copies of the handler share it"
)]
pub type EmailCallback = Arc<dyn Fn(&[u8], &[LogRecord]) -> Result<Email, Thrown> + Send + Sync>;

/// `Email|Closure $email`.
#[derive(Clone)]
pub enum EmailTemplate {
    /// An email that each mail starts from.
    Email(Email),
    /// A callback that builds each email.
    Callback(EmailCallback),
}

impl fmt::Debug for EmailTemplate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Email(email) => f.debug_tuple("Email").field(email).finish(),
            Self::Callback(_) => f.write_str("Callback"),
        }
    }
}

/// `SymfonyMailerHandler`: sends records by a mailer, from an email template or
/// a callback that builds the email.
pub struct SymfonyMailerHandler {
    base: AbstractHandler,
    mailer: SharedMailer,
    email_template: EmailTemplate,
}

impl fmt::Debug for SymfonyMailerHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SymfonyMailerHandler")
            .field("base", &self.base)
            .field("email_template", &self.email_template)
            .finish_non_exhaustive()
    }
}

impl SymfonyMailerHandler {
    /// `new SymfonyMailerHandler($mailer, $email, $level, $bubble)`.
    pub fn new(
        mailer: SharedMailer,
        email: EmailTemplate,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            mailer,
            email_template: email,
        })
    }

    /// `new SymfonyMailerHandler($mailer, $email)`: level `Error`,
    /// bubbling.
    pub fn with_defaults(mailer: SharedMailer, email: EmailTemplate) -> Result<Self, Thrown> {
        Self::new(mailer, email, Level::Error, true)
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `getSubjectFormatter($format)`: a [`LineFormatter`].
    pub fn get_subject_formatter(format: Option<&str>) -> LineFormatter {
        LineFormatter::new(format, None)
    }

    /// `buildMessage($content, $records)`: the template (or what the
    /// callback builds), with the subject formatted for the highest
    /// record, the content as HTML or text, and the date.
    pub fn build_message(&self, content: &[u8], records: &[LogRecord]) -> Result<Email, Thrown> {
        let template = self.email_template.clone();
        let mut message = match template {
            EmailTemplate::Email(email) => email,
            EmailTemplate::Callback(callback) => callback(content, records)?,
        };
        if let Some(highest) = mail_handler::get_highest_record(records) {
            let formatter = Self::get_subject_formatter(message.get_subject());
            let subject = ops::to_string(&formatter.format(highest)?)?;
            message = message.subject(String::from_utf8_lossy(subject.as_bytes()));
        }
        message = if mail_handler::is_html_body(self, content)? {
            message.html(content)
        } else {
            message.text(content)
        };
        Ok(message.date(SystemTime::now()))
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

impl MailHandler for SymfonyMailerHandler {
    /// `send($content, $records)`.
    fn send(&self, content: &[u8], records: &[LogRecord]) -> Result<(), Thrown> {
        self.mailer.send(self.build_message(content, records)?)
    }
}

impl AbstractProcessingHandler for SymfonyMailerHandler {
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

processing_handler!(SymfonyMailerHandler, reset = reset_handler);
