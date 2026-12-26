//! `JsonFormatter`: each record as one JSON document.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/JsonFormatter.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::FormatterInterface;
use super::normalizer_formatter::{self, Normalize, NormalizerFormatter};
use crate::LogRecord;
use crate::throwable::ThrowableObject;

/// How `formatBatch()` joins records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BatchMode {
    /// `BATCH_MODE_JSON`: one JSON array of the records.
    #[default]
    Json = 1,
    /// `BATCH_MODE_NEWLINES`: one JSON document per line.
    Newlines = 2,
}

/// `JsonFormatter`: records as JSON. Empty context and extra are `{}`, or
/// left out.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per PHP option; each is independent of the others"
)]
pub struct JsonFormatter {
    normalizer: NormalizerFormatter,
    batch_mode: BatchMode,
    append_newline: bool,
    ignore_empty_context_and_extra: bool,
    include_stacktraces: bool,
}

impl Default for JsonFormatter {
    fn default() -> Self {
        Self::new(BatchMode::Json, true)
    }
}

impl JsonFormatter {
    /// `new JsonFormatter($batchMode, $appendNewline)`. The two other
    /// flags are [`Self::ignore_empty_context_and_extra`] and
    /// [`Self::include_stacktraces`].
    pub fn new(batch_mode: BatchMode, append_newline: bool) -> Self {
        Self {
            normalizer: NormalizerFormatter::new(None),
            batch_mode,
            append_newline,
            ignore_empty_context_and_extra: false,
            include_stacktraces: false,
        }
    }

    /// The normalizer settings (`NormalizerFormatter`'s methods).
    pub const fn normalizer_mut(&mut self) -> &mut NormalizerFormatter {
        &mut self.normalizer
    }

    /// `getBatchMode()`.
    pub const fn get_batch_mode(&self) -> BatchMode {
        self.batch_mode
    }

    /// `isAppendingNewlines()`.
    pub const fn is_appending_newlines(&self) -> bool {
        self.append_newline
    }

    /// The constructor's `$ignoreEmptyContextAndExtra`.
    pub const fn ignore_empty_context_and_extra(&mut self, ignore: bool) -> &mut Self {
        self.ignore_empty_context_and_extra = ignore;
        self
    }

    /// `includeStacktraces($include)`.
    pub const fn include_stacktraces(&mut self, include: bool) -> &mut Self {
        self.include_stacktraces = include;
        self
    }

    /// `format($record)` as a string.
    pub fn format_json(&self, record: &LogRecord) -> Result<String, Thrown> {
        self.format_with(record, self.append_newline)
    }

    fn format_with(&self, record: &LogRecord, append_newline: bool) -> Result<String, Thrown> {
        format_with(self, record, append_newline)
    }

    /// `JsonFormatter::normalizeRecord($record)`: an empty context or
    /// extra becomes `{}` (an empty `stdClass`), or is left out.
    pub(super) fn normalize_json_record(&self, record: &LogRecord) -> Result<PhpArray, Thrown> {
        let mut normalized = normalizer_formatter::normalize_record(self, record)?;
        for section in ["context", "extra"] {
            let empty = matches!(
                normalized.get(&section.into()),
                Some(Value::Array(values)) if values.is_empty()
            );
            if empty {
                if self.ignore_empty_context_and_extra {
                    normalized.remove(&section.into());
                } else {
                    normalized.insert(section, StdClass::object(PhpArray::new()));
                }
            }
        }
        Ok(normalized)
    }
}

impl Normalize for JsonFormatter {
    fn normalizer(&self) -> &NormalizerFormatter {
        &self.normalizer
    }

    /// `JsonFormatter::normalize()`: scalars as they are, but INF and NAN
    /// as text (JSON has neither), `JsonSerializable` objects kept for
    /// `json_encode()`, `Stringable` objects as their string.
    fn normalize(&self, data: &Value, depth: i64) -> Result<Value, Thrown> {
        match data {
            Value::Float(f) if !f.is_finite() => {
                return normalizer_formatter::normalize(&self.normalizer, data, depth);
            }
            Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
                return Ok(data.clone());
            }
            _ => {}
        }
        if depth > self.normalizer.get_max_normalize_depth() {
            return Ok(normalizer_formatter::over_depth(self).into());
        }
        match data {
            Value::Array(array) => normalizer_formatter::normalize_array(self, array, depth),
            Value::Object(object) => {
                if let Some(date) = self.normalizer.format_date(data) {
                    return Ok(date.into());
                }
                if let Some(e) = ThrowableObject::of(data) {
                    return self.normalize_exception(e, depth);
                }
                if object.json_serialize().is_some() {
                    return Ok(data.clone());
                }
                if let Some(name) = normalizer_formatter::unit_enum_name(object.as_ref()) {
                    return Ok(name.into());
                }
                if let Some(string) = normalizer_formatter::to_string(object.as_ref()) {
                    return Ok(string.map_or_else(|_| Value::from(object.class()), Value::String));
                }
                if object.class() == normalizer_formatter::INCOMPLETE_CLASS {
                    // `new \ArrayObject(get_object_vars($data))`
                    return Ok(StdClass::object(normalizer_formatter::object_vars(
                        object.as_ref(),
                    )));
                }
                Ok(data.clone())
            }
            _ => normalizer_formatter::normalize(&self.normalizer, data, 0),
        }
    }

    /// `normalizeException()`: without the trace unless stack traces are
    /// included.
    fn normalize_exception(&self, e: &ThrowableObject, depth: i64) -> Result<Value, Thrown> {
        let mut data = normalizer_formatter::normalize_exception(self, e, depth)?;
        if !self.include_stacktraces {
            data.remove(&"trace".into());
        }
        Ok(Value::Array(data))
    }
}

/// A `JsonFormatter` and its `normalizeRecord()`, which the subclasses
/// (`LogglyFormatter`, `LogmaticFormatter`, ...) change.
pub(super) trait JsonRecord {
    /// The `JsonFormatter` settings.
    fn json(&self) -> &JsonFormatter;

    /// `normalizeRecord($record)`.
    fn normalize_json(&self, record: &LogRecord) -> Result<PhpArray, Thrown>;
}

impl JsonRecord for JsonFormatter {
    fn json(&self) -> &JsonFormatter {
        self
    }

    fn normalize_json(&self, record: &LogRecord) -> Result<PhpArray, Thrown> {
        self.normalize_json_record(record)
    }
}

/// `JsonFormatter::format($record)` through `this`'s `normalizeRecord()`.
pub(super) fn format_with(
    this: &impl JsonRecord,
    record: &LogRecord,
    append_newline: bool,
) -> Result<String, Thrown> {
    let normalized = this.normalize_json(record)?;
    let mut json = this
        .json()
        .normalizer
        .to_json(&Value::Array(normalized), true)?;
    if append_newline {
        json.push('\n');
    }
    Ok(json)
}

/// `JsonFormatter::formatBatch($records)` through `this`'s
/// `normalizeRecord()`.
pub(super) fn format_batch_with(
    this: &impl JsonRecord,
    records: &[LogRecord],
) -> Result<String, Thrown> {
    match this.json().batch_mode {
        BatchMode::Newlines => {
            let mut lines = Vec::with_capacity(records.len());
            for record in records {
                lines.push(format_with(this, record, false)?);
            }
            Ok(lines.join("\n"))
        }
        BatchMode::Json => {
            let mut formatted = Vec::with_capacity(records.len());
            for record in records {
                formatted.push(Value::Array(this.normalize_json(record)?));
            }
            this.json()
                .normalizer
                .to_json(&Value::Array(PhpArray::list(formatted)), true)
        }
    }
}

impl FormatterInterface for JsonFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_json(record).map(Value::from)
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        format_batch_with(self, records).map(Value::from)
    }
}
