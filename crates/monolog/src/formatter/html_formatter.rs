//! `HtmlFormatter`: records as HTML tables, for mails.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/HtmlFormatter.php

use std::any::Any;

use php2rs_compatibility_tools::value;
use php2rs_compatibility_tools::value::json::JSON_PRETTY_PRINT;
use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};

use super::{FormatterInterface, NormalizerFormatter};
use crate::{Level, LogRecord, utils};

/// `HtmlFormatter`: each record as a title in the level's color and a
/// table of its fields.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HtmlFormatter {
    normalizer: NormalizerFormatter,
}

impl HtmlFormatter {
    /// `new HtmlFormatter($dateFormat)`.
    pub fn new(date_format: Option<&str>) -> Self {
        Self {
            normalizer: NormalizerFormatter::new(date_format),
        }
    }

    /// The normalizer settings (`NormalizerFormatter`'s methods).
    pub const fn normalizer_mut(&mut self) -> &mut NormalizerFormatter {
        &mut self.normalizer
    }

    /// `getLevelColor($level)`: the title's background color.
    pub const fn get_level_color(level: Level) -> &'static str {
        match level {
            Level::Debug => "#CCCCCC",
            Level::Info => "#28A745",
            Level::Notice => "#17A2B8",
            Level::Warning => "#FFC107",
            Level::Error => "#FD7E14",
            Level::Critical => "#DC3545",
            Level::Alert => "#821722",
            Level::Emergency => "#000000",
        }
    }

    /// `addRow($th, $td, $escapeTd)`: one table row. The header is always
    /// escaped; the cell is escaped and put in `<pre>` unless it is HTML
    /// already.
    fn add_row(th: &[u8], td: &[u8], escape_td: bool) -> Vec<u8> {
        let th = utils::htmlspecialchars_noquotes(th);
        let mut row = b"<tr style=\"padding: 4px;text-align: left;\">\n<th style=\"vertical-align: top;background: #ccc;color: #000\" width=\"100\">".to_vec();
        row.extend_from_slice(&th);
        row.extend_from_slice(b":</th>\n<td style=\"padding: 4px;text-align: left;vertical-align: top;background: #eee;color: #000\">");
        if escape_td {
            row.extend_from_slice(b"<pre>");
            row.extend_from_slice(&utils::htmlspecialchars_noquotes(td));
            row.extend_from_slice(b"</pre>");
        } else {
            row.extend_from_slice(td);
        }
        row.extend_from_slice(b"</td>\n</tr>");
        row
    }

    /// `addTitle($title, $level)`.
    fn add_title(title: &str, level: Level) -> Vec<u8> {
        let mut out = b"<h1 style=\"background: ".to_vec();
        out.extend_from_slice(Self::get_level_color(level).as_bytes());
        out.extend_from_slice(b";color: #ffffff;padding: 5px;\" class=\"monolog-output\">");
        out.extend_from_slice(&utils::htmlspecialchars_noquotes(title.as_bytes()));
        out.extend_from_slice(b"</h1>");
        out
    }

    /// The embedded table of a context or extra array.
    fn embedded_table(&self, values: &value::PhpArray) -> Result<Vec<u8>, Thrown> {
        let mut table = b"<table cellspacing=\"1\" width=\"100%\">".to_vec();
        for (key, value) in values.iter() {
            table.extend(Self::add_row(
                &key.bytes(),
                &self.convert_to_string(value)?,
                true,
            ));
        }
        table.extend_from_slice(b"</table>");
        Ok(table)
    }

    /// `format($record)` as a string.
    pub fn format_html(&self, record: &LogRecord) -> Result<PhpString, Thrown> {
        let mut output = Self::add_title(record.level.get_name(), record.level);
        output.extend_from_slice(
            b"<table cellspacing=\"1\" width=\"100%\" class=\"monolog-output\">",
        );
        output.extend(Self::add_row(b"Message", record.message.as_bytes(), true));
        let time = self
            .normalizer
            .format_date(&record.datetime.clone().object())
            .unwrap_or_default();
        output.extend(Self::add_row(b"Time", time.as_bytes(), true));
        output.extend(Self::add_row(b"Channel", record.channel.as_bytes(), true));
        if !record.context.is_empty() {
            let table = self.embedded_table(&record.context)?;
            output.extend(Self::add_row(b"Context", &table, false));
        }
        if !record.extra.is_empty() {
            let table = self.embedded_table(&record.extra)?;
            output.extend(Self::add_row(b"Extra", &table, false));
        }
        output.extend_from_slice(b"</table>");
        Ok(output.into())
    }

    /// `convertToString($data)`: scalars as PHP casts them, anything else
    /// normalized and pretty-printed as JSON.
    fn convert_to_string(&self, data: &Value) -> Result<Vec<u8>, Thrown> {
        if matches!(data, Value::Float(f) if f.is_nan()) {
            return Ok(b"NaN".to_vec());
        }
        if let Some(string) = data
            .to_php_string()
            .filter(|_| !matches!(data, Value::Resource(_)))
        {
            return Ok(string.as_bytes().to_vec());
        }
        let data = self.normalizer.normalize_value(data)?;
        utils::json_encode(
            &data,
            Some(JSON_PRETTY_PRINT | utils::DEFAULT_JSON_FLAGS),
            true,
        )
        .map(String::into_bytes)
    }
}

impl FormatterInterface for HtmlFormatter {
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }

    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_html(record).map(Value::String)
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut message = Vec::new();
        for record in records {
            message.extend_from_slice(self.format_html(record)?.as_bytes());
        }
        Ok(Value::String(message.into()))
    }
}
