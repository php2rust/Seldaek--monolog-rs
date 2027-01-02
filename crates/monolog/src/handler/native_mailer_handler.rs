//! `NativeMailerHandler`: sends records by PHP's `mail()`.
//!
//! PHP's `mail()` on Unix pipes the mail to `sendmail -t -i` with the
//! additional parameters; that is the default mail function here.
//! [`NativeMailerHandler::with_mail`] takes another, as the tests
//! replace the protected `mail()` method.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/NativeMailerHandler.php

use std::fmt;
use std::io::Write as _;
use std::process::{Command, Stdio};
#[expect(
    clippy::disallowed_types,
    reason = "a PHP callable is a handle: copies of the handler share it"
)]
use std::sync::Arc;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::{Thrown, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::mail_handler::{self, MailHandler};
use crate::formatter::{FormatterInterface, LineFormatter};
use crate::shared::lock;
use crate::wordwrap::wordwrap;
use crate::{Level, LevelSpec, LogRecord, SharedFormatter};

/// `mail($to, $subject, $content, $headers, $parameters)`.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP callable is a handle: copies of the handler share it"
)]
pub type MailFunction = Arc<dyn Fn(&str, &[u8], &[u8], &str, &str) + Send + Sync>;

/// `sendmail_path`'s default on Unix.
const SENDMAIL: &str = "/usr/sbin/sendmail";

/// PHP's `mail()`: the mail to `sendmail -t -i`, which reads the
/// recipients from the headers. A failure is ignored, as the handler
/// ignores `mail()`'s answer.
fn sendmail(to: &str, subject: &[u8], content: &[u8], headers: &str, parameters: &str) {
    let Ok(mut child) = Command::new(SENDMAIL)
        .args(["-t", "-i"])
        .args(parameters.split_whitespace())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let mut mail = format!("To: {to}\nSubject: ").into_bytes();
        mail.extend_from_slice(subject);
        mail.push(b'\n');
        mail.extend_from_slice(headers.trim_end_matches(['\r', '\n']).as_bytes());
        mail.extend_from_slice(b"\n\n");
        mail.extend_from_slice(content);
        let _ = stdin.write_all(&mail);
    }
    let _ = child.wait();
}

/// The settings that the setters change.
#[derive(Debug)]
struct Settings {
    /// `$headers`.
    headers: Vec<String>,
    /// `$parameters`.
    parameters: Vec<String>,
    /// `$contentType`.
    content_type: Option<String>,
    /// `$encoding`.
    encoding: String,
}

/// `NativeMailerHandler`: sends records by PHP's `mail()`.
pub struct NativeMailerHandler {
    base: AbstractHandler,
    to: Vec<String>,
    subject: String,
    max_column_width: usize,
    settings: Mutex<Settings>,
    mail: MailFunction,
}

impl fmt::Debug for NativeMailerHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NativeMailerHandler")
            .field("base", &self.base)
            .field("to", &self.to)
            .field("subject", &self.subject)
            .field("max_column_width", &self.max_column_width)
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

/// Fails when `value` holds a line break.
fn check_newlines(value: &str, message: &str) -> Result<(), Thrown> {
    if value.contains(['\n', '\r']) {
        return Err(Thrown::new("InvalidArgumentException", message, 0));
    }
    Ok(())
}

impl NativeMailerHandler {
    /// `new NativeMailerHandler($to, $subject, $from, $level, $bubble,
    /// $maxColumnWidth)`. The subject is a [`LineFormatter`] format.
    pub fn new(
        to: &[&str],
        subject: &str,
        from: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
        max_column_width: usize,
    ) -> Result<Self, Thrown> {
        #[expect(
            clippy::disallowed_types,
            reason = "a PHP callable is a handle: copies of the handler share it"
        )]
        let mail: MailFunction = Arc::new(sendmail);
        Self::with_mail(to, subject, from, level, bubble, max_column_width, mail)
    }

    /// [`Self::new`] with another `mail()`.
    pub fn with_mail(
        to: &[&str],
        subject: &str,
        from: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
        max_column_width: usize,
        mail: MailFunction,
    ) -> Result<Self, Thrown> {
        let handler = Self {
            base: AbstractHandler::new(level, bubble)?,
            to: to.iter().map(|to| (*to).to_owned()).collect(),
            subject: subject.to_owned(),
            max_column_width,
            settings: Mutex::new(Settings {
                headers: Vec::new(),
                parameters: Vec::new(),
                content_type: None,
                encoding: "utf-8".to_owned(),
            }),
            mail,
        };
        handler.add_header(&[&format!("From: {from}")])?;
        Ok(handler)
    }

    /// `new NativeMailerHandler($to, $subject, $from)`: level `Error`,
    /// bubbling, lines of 70 columns.
    pub fn with_defaults(to: &[&str], subject: &str, from: &str) -> Result<Self, Thrown> {
        Self::new(to, subject, from, Level::Error, true, 70)
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `addHeader($headers)`: adds headers; one with a line break fails.
    pub fn add_header(&self, headers: &[&str]) -> Result<&Self, Thrown> {
        for header in headers {
            check_newlines(
                header,
                "Headers can not contain newline characters for security reasons",
            )?;
            lock(&self.settings).headers.push((*header).to_owned());
        }
        Ok(self)
    }

    /// `addParameter($parameters)`: adds parameters for `mail()`.
    pub fn add_parameter(&self, parameters: &[&str]) -> &Self {
        lock(&self.settings)
            .parameters
            .extend(parameters.iter().map(|p| (*p).to_owned()));
        self
    }

    /// `getContentType()`.
    pub fn get_content_type(&self) -> Option<String> {
        lock(&self.settings).content_type.clone()
    }

    /// `getEncoding()`.
    pub fn get_encoding(&self) -> String {
        lock(&self.settings).encoding.clone()
    }

    /// `setContentType($contentType)`; one with a line break fails.
    pub fn set_content_type(&self, content_type: &str) -> Result<&Self, Thrown> {
        check_newlines(
            content_type,
            "The content type can not contain newline characters to prevent email header injection",
        )?;
        lock(&self.settings).content_type = Some(content_type.to_owned());
        Ok(self)
    }

    /// `setEncoding($encoding)`; one with a line break fails.
    pub fn set_encoding(&self, encoding: &str) -> Result<&Self, Thrown> {
        check_newlines(
            encoding,
            "The encoding can not contain newline characters to prevent email header injection",
        )?;
        encoding.clone_into(&mut lock(&self.settings).encoding);
        Ok(self)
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

impl MailHandler for NativeMailerHandler {
    /// `send($content, $records)`: one `mail()` per recipient. Text that
    /// is not HTML is wrapped at the maximum column width.
    fn send(&self, content: &[u8], records: &[LogRecord]) -> Result<(), Thrown> {
        let content_type = match self.get_content_type() {
            Some(content_type) => content_type,
            None if mail_handler::is_html_body(self, content)? => "text/html".to_owned(),
            None => "text/plain".to_owned(),
        };
        let content = if content_type == "text/html" {
            content.to_vec()
        } else {
            wordwrap(content, self.max_column_width)
        };
        let (mut headers, parameters) = {
            let settings = lock(&self.settings);
            (
                format!("{}\r\n", settings.headers.join("\r\n")),
                settings.parameters.join(" "),
            )
        };
        headers = headers.trim_start_matches(['\r', '\n']).to_owned();
        headers.push_str("Content-type: ");
        headers.push_str(&content_type);
        headers.push_str("; charset=");
        headers.push_str(&self.get_encoding());
        headers.push_str("\r\n");
        if content_type == "text/html" && !headers.contains("MIME-Version:") {
            headers.push_str("MIME-Version: 1.0\r\n");
        }
        let subject = match mail_handler::get_highest_record(records) {
            Some(record) => {
                ops::to_string(&LineFormatter::new(Some(&self.subject), None).format(record)?)?
                    .as_bytes()
                    .to_vec()
            }
            None => Vec::new(),
        };
        for to in &self.to {
            (self.mail)(to, &subject, &content, &headers, &parameters);
        }
        Ok(())
    }
}

impl AbstractProcessingHandler for NativeMailerHandler {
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

processing_handler!(NativeMailerHandler, reset = reset_handler);
