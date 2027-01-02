//! `MongoDBFormatter`: records as documents for MongoDB: dates as BSON
//! `UTCDateTime`, exceptions and objects as arrays, nesting cut at a
//! depth.
//!
//! PHP's `MongoDB\BSON` types are [`BsonObject`]s here: a PHP object
//! that holds a `bson` crate value. The formatter keeps them as they
//! are, and `MongoDBHandler` writes them into the document.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/MongoDBFormatter.php

use bson::Bson;
use php2rs_compatibility_tools::date::object;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};

use super::FormatterInterface;
use crate::throwable::{Frame, ThrowableObject};
use crate::{JsonSerializableDateTimeImmutable, LogRecord, utils};

/// A PHP `MongoDB\BSON` object (`UTCDateTime`, `ObjectId`, `Regex` and
/// the others) around its `bson` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BsonObject(pub Bson);

impl BsonObject {
    /// The object as a PHP value.
    pub fn object(self) -> Value {
        Value::new_object(self)
    }

    /// The BSON object a PHP value holds, if it is one.
    pub fn of(value: &Value) -> Option<&Self> {
        match value {
            Value::Object(object) => object.downcast_ref::<Self>(),
            _ => None,
        }
    }

    /// `new UTCDateTime($milliseconds)`.
    pub fn utc_date_time(milliseconds: i64) -> Value {
        Self(Bson::DateTime(bson::DateTime::from_millis(milliseconds))).object()
    }
}

impl PhpObject for BsonObject {
    fn class(&self) -> &str {
        match &self.0 {
            Bson::DateTime(_) => "MongoDB\\BSON\\UTCDateTime",
            Bson::ObjectId(_) => "MongoDB\\BSON\\ObjectId",
            Bson::RegularExpression(_) => "MongoDB\\BSON\\Regex",
            Bson::Timestamp(_) => "MongoDB\\BSON\\Timestamp",
            Bson::Binary(_) => "MongoDB\\BSON\\Binary",
            Bson::Decimal128(_) => "MongoDB\\BSON\\Decimal128",
            Bson::JavaScriptCode(_) | Bson::JavaScriptCodeWithScope(_) => {
                "MongoDB\\BSON\\Javascript"
            }
            Bson::Int64(_) => "MongoDB\\BSON\\Int64",
            Bson::MaxKey => "MongoDB\\BSON\\MaxKey",
            Bson::MinKey => "MongoDB\\BSON\\MinKey",
            Bson::Symbol(_) => "MongoDB\\BSON\\Symbol",
            Bson::Undefined => "MongoDB\\BSON\\Undefined",
            Bson::DbPointer(_) => "MongoDB\\BSON\\DBPointer",
            Bson::Array(_) => "MongoDB\\BSON\\PackedArray",
            _ => "MongoDB\\BSON\\Document",
        }
    }

    /// The public properties: BSON types have none.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// `__toString()`: milliseconds for `UTCDateTime`, hex for
    /// `ObjectId`, `/pattern/flags` for `Regex`.
    fn to_php_string(&self) -> Option<PhpString> {
        match &self.0 {
            Bson::DateTime(date) => Some(date.timestamp_millis().to_string().into()),
            Bson::ObjectId(id) => Some(id.to_hex().into()),
            Bson::RegularExpression(regex) => {
                Some(format!("/{}/{}", regex.pattern, regex.options).into())
            }
            _ => None,
        }
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case("MongoDB\\BSON\\Type")
    }
}

/// `MongoDBFormatter`: records as documents for MongoDB: dates as BSON
/// `UTCDateTime`, exceptions and objects as arrays, nesting cut at a depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MongoDBFormatter {
    exception_trace_as_string: bool,
    max_nesting_level: i64,
}

impl Default for MongoDBFormatter {
    fn default() -> Self {
        Self::new(3, true)
    }
}

impl MongoDBFormatter {
    /// `new MongoDBFormatter($maxNestingLevel, $exceptionTraceAsString)`:
    /// a level of 0 (or below) does not cut.
    pub fn new(max_nesting_level: i64, exception_trace_as_string: bool) -> Self {
        Self {
            exception_trace_as_string,
            max_nesting_level: max_nesting_level.max(0),
        }
    }

    /// `$exceptionTraceAsString`.
    pub const fn exception_trace_as_string(&self) -> bool {
        self.exception_trace_as_string
    }

    /// `$maxNestingLevel`.
    pub const fn max_nesting_level(&self) -> i64 {
        self.max_nesting_level
    }

    /// `format($record)` as an array.
    pub fn format_record(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_array(record.to_array(), 0)
    }

    /// `formatArray($array, $nestingLevel)`.
    fn format_array(&self, mut array: PhpArray, nesting_level: i64) -> Result<Value, Thrown> {
        if self.max_nesting_level > 0 && nesting_level > self.max_nesting_level {
            return Ok("[...]".into());
        }
        let keys: Vec<Key> = array.keys().cloned().collect();
        for name in keys {
            let Some(value) = array.get(&name) else {
                continue;
            };
            let formatted = if let Some(milliseconds) = date_milliseconds(value) {
                Some(BsonObject::utc_date_time(milliseconds))
            } else if let Some(exception) = ThrowableObject::of(value) {
                Some(self.format_exception(exception, nesting_level + 1)?)
            } else if let Value::Array(inner) = value {
                Some(self.format_array(inner.clone(), nesting_level + 1)?)
            } else if let Value::Object(object) = value
                && !object.instance_of("MongoDB\\BSON\\Type")
            {
                Some(self.format_object(&**object, nesting_level + 1)?)
            } else {
                None
            };
            if let Some(formatted) = formatted {
                array.insert(name, formatted);
            }
        }
        Ok(Value::Array(array))
    }

    /// `formatObject($value, $nestingLevel)`: the public properties and
    /// the class.
    fn format_object(&self, value: &dyn PhpObject, nesting_level: i64) -> Result<Value, Thrown> {
        let mut object_vars = value.properties();
        object_vars.insert("class", utils::get_class(value).into());
        self.format_array(object_vars, nesting_level)
    }

    /// `formatException($exception, $nestingLevel)`.
    fn format_exception(
        &self,
        exception: &ThrowableObject,
        nesting_level: i64,
    ) -> Result<Value, Thrown> {
        let mut formatted = PhpArray::new();
        formatted.insert("class", utils::get_class(exception).into());
        formatted.insert("message", exception.message().into());
        formatted.insert("code", exception.code().into());
        formatted.insert(
            "file",
            format!("{}:{}", exception.file(), exception.line()).into(),
        );
        if self.exception_trace_as_string {
            formatted.insert("trace", exception.trace_as_string().into());
        } else {
            formatted.insert(
                "trace",
                Value::Array(PhpArray::list(exception.trace().iter().map(frame_array))),
            );
        }
        self.format_array(formatted, nesting_level)
    }
}

/// One frame of `getTrace()` as PHP's array.
fn frame_array(frame: &Frame) -> Value {
    let mut array = PhpArray::new();
    if let Some(file) = &frame.file {
        array.insert("file", file.as_str().into());
    }
    if let Some(line) = frame.line {
        array.insert("line", line.into());
    }
    array.insert("function", frame.function.as_str().into());
    if let Some(class) = &frame.class {
        array.insert("class", class.as_str().into());
    }
    if let Some(call_type) = &frame.call_type {
        array.insert("type", call_type.as_str().into());
    }
    Value::Array(array)
}

/// `formatDate($value)`'s milliseconds,
/// `(int) floor(((float) $value->format('U.u')) * 1000)`, for a
/// `DateTimeInterface`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "PHP's (int) cast of the floored milliseconds"
)]
fn date_milliseconds(value: &Value) -> Option<i64> {
    let seconds = if let Some(date) = JsonSerializableDateTimeImmutable::of(value) {
        date.format("U.u")
    } else {
        object::date_of(value)?.format("U.u")
    };
    let seconds: f64 = seconds.parse().ok()?;
    Some((seconds * 1000.0).floor() as i64)
}

impl FormatterInterface for MongoDBFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_record(record)
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut formatted = Vec::with_capacity(records.len());
        for record in records {
            formatted.push(self.format_record(record)?);
        }
        Ok(Value::Array(PhpArray::list(formatted)))
    }
}
