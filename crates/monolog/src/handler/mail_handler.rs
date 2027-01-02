//! `MailHandler`: the base of the handlers that send records by mail.
//! A batch goes out as one mail.
//!
//! PHP's abstract class is the [`MailHandler`] trait. A mailer
//! implements [`AbstractProcessingHandler`] with this module's
//! [`handle_batch`], [`write()`] and [`default_formatter`].
//!
//! Upstream: monolog/monolog src/Monolog/Handler/MailHandler.php

use php2rs_compatibility_tools::value::{Thrown, ops};

use super::AbstractProcessingHandler;
use crate::formatter::{HtmlFormatter, LineFormatter};
use crate::{LogRecord, SharedFormatter, shared, utils};

/// `MailHandler`'s abstract method.
pub trait MailHandler: AbstractProcessingHandler {
    /// `send($content, $records)`: sends a mail with `content` for
    /// `records`.
    fn send(&self, content: &[u8], records: &[LogRecord]) -> Result<(), Thrown>;
}

/// `handleBatch($records)`: the records at or above the handler's
/// level, processed, formatted together and sent as one mail.
pub fn handle_batch<H>(handler: &H, records: Vec<LogRecord>) -> Result<(), Thrown>
where
    H: MailHandler + ?Sized,
{
    let base = handler.base();
    let mut messages = Vec::new();
    for record in records {
        if record.level.is_lower_than(base.get_level()) {
            continue;
        }
        let record = if base.has_processors() {
            base.process_record(record)?
        } else {
            record
        };
        messages.push(record);
    }
    if !messages.is_empty() {
        let content = ops::to_string(&handler.get_formatter()?.format_batch(&messages)?)?;
        handler.send(content.as_bytes(), &messages)?;
    }
    Ok(())
}

/// `write($record)`: one mail for the record.
pub fn write<H>(handler: &H, record: LogRecord) -> Result<(), Thrown>
where
    H: MailHandler + ?Sized,
{
    let content = ops::to_string(&record.formatted)?;
    handler.send(content.as_bytes(), &[record])
}

/// `getHighestRecord($records)`: the first record of the highest level.
pub fn get_highest_record(records: &[LogRecord]) -> Option<&LogRecord> {
    let mut highest: Option<&LogRecord> = None;
    for record in records {
        if highest.is_none_or(|h| record.level.is_higher_than(h.level)) {
            highest = Some(record);
        }
    }
    highest
}

/// `isHtmlBody($body)`: whether the body is sent as `text/html`.
///
/// The formatter tells where possible: a plain-text `LineFormatter`'s body
/// can start with whatever the log message starts with, so its first byte
/// would let a message choose the content type of the mail.
pub fn is_html_body<H>(handler: &H, body: &[u8]) -> Result<bool, Thrown>
where
    H: MailHandler + ?Sized,
{
    let formatter = utils::unwrap_formatter(&handler.get_formatter()?);
    if let Some(formatter) = formatter.as_any() {
        if formatter.is::<HtmlFormatter>() {
            return Ok(true);
        }
        if let Some(formatter) = formatter.downcast_ref::<LineFormatter>() {
            // ltrim()
            let format = formatter
                .get_format()
                .trim_start_matches([' ', '\n', '\r', '\t', '\x0B', '\0']);
            return Ok(format.starts_with('<'));
        }
    }
    Ok(body.first() == Some(&b'<'))
}

/// `getDefaultFormatter()`: an [`HtmlFormatter`].
#[expect(
    clippy::unnecessary_wraps,
    reason = "the getDefaultFormatter() signature"
)]
pub fn default_formatter() -> Result<SharedFormatter, Thrown> {
    Ok(shared(HtmlFormatter::new(None)))
}
