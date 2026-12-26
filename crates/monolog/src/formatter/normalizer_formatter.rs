//! `NormalizerFormatter`: turns a record into plain arrays and scalars
//! that any output can take.
//!
//! `SoapFault`'s fields are public properties of the exception
//! ([`ThrowableObject::with_property`]); anonymous classes are named
//! without their parent class (see [`utils::get_class_name`]).
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/NormalizerFormatter.php

use std::any::Any;
use std::path::MAIN_SEPARATOR;

use php2rs_compatibility_tools::date::object;
use php2rs_compatibility_tools::value::json::{self, JSON_PRETTY_PRINT};
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value, stream};

use super::FormatterInterface;
use crate::throwable::ThrowableObject;
use crate::{JsonSerializableDateTimeImmutable, Level, LogRecord, utils};

/// `NormalizerFormatter`: dates as strings, objects as
/// `[class => data]`, exceptions as arrays, with depth and size limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizerFormatter {
    date_format: String,
    max_normalize_depth: i64,
    max_normalize_item_count: i64,
    max_trace_length: Option<i64>,
    json_encode_options: i64,
    base_path: String,
    use_rfc5424_level: bool,
}

impl Default for NormalizerFormatter {
    fn default() -> Self {
        Self::new(None)
    }
}

impl NormalizerFormatter {
    /// `NormalizerFormatter::SIMPLE_DATE`.
    pub const SIMPLE_DATE: &'static str = "Y-m-d\\TH:i:sP";

    /// `new NormalizerFormatter($dateFormat)`; `None` is
    /// [`Self::SIMPLE_DATE`].
    pub fn new(date_format: Option<&str>) -> Self {
        Self {
            date_format: date_format.unwrap_or(Self::SIMPLE_DATE).to_owned(),
            max_normalize_depth: 9,
            max_normalize_item_count: 1000,
            max_trace_length: None,
            json_encode_options: utils::DEFAULT_JSON_FLAGS,
            base_path: String::new(),
            use_rfc5424_level: false,
        }
    }

    /// `getDateFormat()`.
    pub fn get_date_format(&self) -> &str {
        &self.date_format
    }

    /// `setDateFormat($dateFormat)`.
    pub fn set_date_format(&mut self, date_format: &str) -> &mut Self {
        date_format.clone_into(&mut self.date_format);
        self
    }

    /// `getMaxNormalizeDepth()`.
    pub const fn get_max_normalize_depth(&self) -> i64 {
        self.max_normalize_depth
    }

    /// `setMaxNormalizeDepth($maxNormalizeDepth)`: the deepest level that
    /// is normalized.
    pub const fn set_max_normalize_depth(&mut self, depth: i64) -> &mut Self {
        self.max_normalize_depth = depth;
        self
    }

    /// `getMaxNormalizeItemCount()`.
    pub const fn get_max_normalize_item_count(&self) -> i64 {
        self.max_normalize_item_count
    }

    /// `setMaxNormalizeItemCount($maxNormalizeItemCount)`: the most items
    /// of one array that are normalized.
    pub const fn set_max_normalize_item_count(&mut self, count: i64) -> &mut Self {
        self.max_normalize_item_count = count;
        self
    }

    /// `getMaxTraceLength()`.
    pub const fn get_max_trace_length(&self) -> Option<i64> {
        self.max_trace_length
    }

    /// `setMaxTraceLength($maxTraceLength)`: the most trace frames of an
    /// exception; `None` keeps all of them.
    pub const fn set_max_trace_length(&mut self, length: Option<i64>) -> &mut Self {
        self.max_trace_length = length;
        self
    }

    /// `setJsonPrettyPrint($enable)`.
    pub const fn set_json_pretty_print(&mut self, enable: bool) -> &mut Self {
        if enable {
            self.json_encode_options |= JSON_PRETTY_PRINT;
        } else {
            self.json_encode_options &= !JSON_PRETTY_PRINT;
        }
        self
    }

    /// `useRfc5424Level($use)`: writes the RFC 5424 severity (0 to 7) in
    /// the record's `level` field instead of Monolog's own value (100 to
    /// 600). A formatter that does not write the field ignores it.
    pub const fn use_rfc5424_level(&mut self, enable: bool) -> &mut Self {
        self.use_rfc5424_level = enable;
        self
    }

    /// The level in the `level` field, as [`Self::use_rfc5424_level`] says.
    pub(super) const fn level_field(&self, level: Level) -> i64 {
        if self.use_rfc5424_level {
            level.to_rfc5424_level()
        } else {
            level.value()
        }
    }

    /// The protected `$useRfc5424Level`.
    pub(super) const fn uses_rfc5424_level(&self) -> bool {
        self.use_rfc5424_level
    }

    /// `setBasePath($path)`: a prefix removed from exception file paths.
    pub fn set_base_path(&mut self, path: &str) -> &mut Self {
        self.base_path = with_separator(path);
        self
    }

    /// `addJsonEncodeOption($option)`.
    pub const fn add_json_encode_option(&mut self, option: i64) -> &mut Self {
        self.json_encode_options |= option;
        self
    }

    /// `removeJsonEncodeOption($option)`.
    pub const fn remove_json_encode_option(&mut self, option: i64) -> &mut Self {
        self.json_encode_options &= !option;
        self
    }

    /// `normalizeValue($data)`: one value, normalized.
    pub fn normalize_value(&self, data: &Value) -> Result<Value, Thrown> {
        self.normalize(data, 0)
    }

    /// `normalizeRecord($record)`: the record's array, normalized.
    pub fn normalize_record(&self, record: &LogRecord) -> Result<PhpArray, Thrown> {
        normalize_record(self, record)
    }

    /// `toJson($data, $ignoreErrors)`.
    pub fn to_json(&self, data: &Value, ignore_errors: bool) -> Result<String, Thrown> {
        utils::json_encode(data, Some(self.json_encode_options), ignore_errors)
    }

    /// The prefix [`Self::set_base_path`] set, with its separator.
    pub fn base_path(&self) -> &str {
        &self.base_path
    }

    /// `formatDate($date)`: `(string) $date` for Monolog's own date with
    /// the default format, else `format()` with the formatter's format.
    pub fn format_date(&self, data: &Value) -> Option<String> {
        if let Some(date) = JsonSerializableDateTimeImmutable::of(data) {
            if self.date_format == Self::SIMPLE_DATE {
                return Some(date.to_string());
            }
            return Some(date.format(&self.date_format));
        }
        object::date_of(data).map(|date| date.format(&self.date_format))
    }

    fn normalize(&self, data: &Value, depth: i64) -> Result<Value, Thrown> {
        normalize(self, data, depth)
    }
}

impl FormatterInterface for NormalizerFormatter {
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }

    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        Ok(Value::Array(self.normalize_record(record)?))
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut formatted = PhpArray::new();
        for (index, record) in (0_i64..).zip(records) {
            formatted.insert(index, self.format(record)?);
        }
        Ok(Value::Array(formatted))
    }
}

/// `rtrim($path, DIRECTORY_SEPARATOR) . DIRECTORY_SEPARATOR`, for a
/// path that is not empty.
pub fn with_separator(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    format!("{}{MAIN_SEPARATOR}", path.trim_end_matches(MAIN_SEPARATOR))
}

/// The overridable steps of normalization: `normalize()` and
/// `normalizeException()`, as the subclasses change them.
pub trait Normalize {
    /// The normalizer settings.
    fn normalizer(&self) -> &NormalizerFormatter;

    /// `normalize($data, $depth)`.
    fn normalize(&self, data: &Value, depth: i64) -> Result<Value, Thrown>;

    /// `normalizeException($e, $depth)`.
    fn normalize_exception(&self, e: &ThrowableObject, depth: i64) -> Result<Value, Thrown>;
}

impl Normalize for NormalizerFormatter {
    fn normalizer(&self) -> &NormalizerFormatter {
        self
    }

    fn normalize(&self, data: &Value, depth: i64) -> Result<Value, Thrown> {
        normalize(self, data, depth)
    }

    fn normalize_exception(&self, e: &ThrowableObject, depth: i64) -> Result<Value, Thrown> {
        normalize_exception(self, e, depth).map(Value::Array)
    }
}

/// `normalizeRecord($record)` through `this`'s steps.
pub fn normalize_record(this: &impl Normalize, record: &LogRecord) -> Result<PhpArray, Thrown> {
    match this.normalize(&Value::Array(record.to_array()), 0)? {
        Value::Array(mut array) => {
            if this.normalizer().uses_rfc5424_level() {
                array.insert("level", record.level.to_rfc5424_level().into());
            }
            Ok(array)
        }
        _ => Ok(PhpArray::new()),
    }
}

/// `'Over N levels deep, aborting normalization'`.
pub fn over_depth(this: &impl Normalize) -> String {
    format!(
        "Over {} levels deep, aborting normalization",
        this.normalizer().max_normalize_depth
    )
}

/// The array loop of `normalize()`: at most `maxNormalizeItemCount`
/// items, then a `...` entry.
pub fn normalize_array(
    this: &impl Normalize,
    array: &PhpArray,
    depth: i64,
) -> Result<Value, Thrown> {
    let max = this.normalizer().max_normalize_item_count;
    let mut normalized = PhpArray::new();
    for (count, (key, value)) in (1_i64..).zip(array.iter()) {
        if count > max {
            normalized.insert(
                "...",
                format!(
                    "Over {max} items ({} total), aborting normalization",
                    array.len()
                )
                .into(),
            );
            break;
        }
        normalized.insert(key.clone(), this.normalize(value, depth + 1)?);
    }
    Ok(Value::Array(normalized))
}

/// `NormalizerFormatter::normalize()`.
pub fn normalize(this: &impl Normalize, data: &Value, depth: i64) -> Result<Value, Thrown> {
    match data {
        Value::Float(f) if f.is_infinite() => {
            return Ok(if *f > 0.0 { "INF" } else { "-INF" }.into());
        }
        Value::Float(f) if f.is_nan() => return Ok("NaN".into()),
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
            return Ok(data.clone());
        }
        _ => {}
    }
    if depth > this.normalizer().max_normalize_depth {
        return Ok(over_depth(this).into());
    }
    match data {
        Value::Array(array) => normalize_array(this, array, depth),
        Value::Object(object) => {
            if let Some(date) = this.normalizer().format_date(data) {
                return Ok(date.into());
            }
            if let Some(e) = ThrowableObject::of(data) {
                return this.normalize_exception(e, depth);
            }
            let value = if let Some(serialized) = object.json_serialize() {
                serialized?
            } else if let Some(name) = unit_enum_name(object.as_ref()) {
                name.into()
            } else if object.class() == INCOMPLETE_CLASS {
                Value::String(
                    object
                        .property(INCOMPLETE_CLASS_NAME.as_bytes())
                        .and_then(|name| name.to_php_string())
                        .unwrap_or_default(),
                )
            } else if let Some(string) = to_string(object.as_ref()) {
                // if the toString method is failing, use the default behavior
                string.map_or_else(
                    |_| object_as_array(this.normalizer(), data),
                    |string| Ok(Value::String(string)),
                )?
            } else {
                object_as_array(this.normalizer(), data)?
            };
            let mut normalized = PhpArray::new();
            normalized.insert(utils::get_class_name(object.class()), value);
            Ok(Value::Array(normalized))
        }
        Value::Resource(resource) => {
            Ok(format!("[resource({})]", stream::get_resource_type(resource)).into())
        }
        _ => Ok(data.clone()),
    }
}

/// `json_decode($this->toJson($data, true), true)`.
fn object_as_array(formatter: &NormalizerFormatter, data: &Value) -> Result<Value, Thrown> {
    let json = formatter.to_json(data, true)?;
    Ok(json::decode_assoc(json.as_bytes(), 512, false).unwrap_or_default())
}

/// The `SoapFault` fields that the formatters add, in order: `faultcode`,
/// `faultactor` and `detail` when they are set; a `detail` that is an
/// object or an array as JSON.
pub fn soap_fault_fields(
    formatter: &NormalizerFormatter,
    e: &ThrowableObject,
) -> Result<Vec<(&'static str, Value)>, Thrown> {
    let mut fields = Vec::new();
    for name in ["faultcode", "faultactor"] {
        if let Some(value) = e.property(name.as_bytes()).filter(|value| !value.is_null()) {
            fields.push((name, value));
        }
    }
    match e.property(b"detail") {
        Some(detail @ Value::String(_)) => fields.push(("detail", detail)),
        Some(detail @ (Value::Object(_) | Value::Array(_))) => {
            fields.push(("detail", formatter.to_json(&detail, true)?.into()));
        }
        _ => {}
    }
    Ok(fields)
}

/// `__PHP_Incomplete_Class`, the class of an object that `unserialize()`
/// could not make.
pub const INCOMPLETE_CLASS: &str = "__PHP_Incomplete_Class";

/// The property of an incomplete object that holds its class name.
pub const INCOMPLETE_CLASS_NAME: &str = "__PHP_Incomplete_Class_Name";

/// `$data->name` of an enum case without a backing value, which
/// `json_encode()` cannot write.
pub fn unit_enum_name(object: &dyn PhpObject) -> Option<&str> {
    object
        .downcast_ref::<EnumCase>()
        .filter(|case| case.value().is_none())
        .map(EnumCase::name)
}

/// `get_object_vars($data)`: the public properties.
pub fn object_vars(object: &dyn PhpObject) -> PhpArray {
    object
        .properties()
        .iter()
        .filter(|(key, _)| !key.bytes().starts_with(b"\0"))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// `$data->__toString()` when `method_exists($data, '__toString')`, with
/// what it throws; `None` for an object without the method.
pub fn to_string(object: &dyn PhpObject) -> Option<Result<PhpString, Thrown>> {
    if let Some(string) = object.to_php_string() {
        return Some(Ok(string));
    }
    if !object
        .methods()
        .iter()
        .any(|method| method.eq_ignore_ascii_case("__toString"))
    {
        return None;
    }
    object
        .call_method("__toString", &[])
        .map(|result| result.map(|value| value.to_php_string().unwrap_or_default()))
}

/// `NormalizerFormatter::normalizeException()`.
pub fn normalize_exception(
    this: &impl Normalize,
    e: &ThrowableObject,
    depth: i64,
) -> Result<PhpArray, Thrown> {
    let normalizer = this.normalizer();
    if depth > normalizer.max_normalize_depth {
        return Ok(PhpArray::list([over_depth(this).into()]));
    }
    let base_path = normalizer.base_path();
    let file = strip_prefix(e.file(), base_path);
    let mut data = PhpArray::new();
    data.insert("class", utils::get_class_name(e.class()).into());
    data.insert("message", Value::String(e.thrown().message.clone()));
    data.insert("code", e.code().into());
    data.insert("file", format!("{file}:{}", e.line()).into());

    if e.instance_of("SoapFault") {
        for (name, value) in soap_fault_fields(normalizer, e)? {
            data.insert(name, value);
        }
    }

    let frames = e.trace();
    let length = match normalizer.max_trace_length {
        None => frames.len(),
        Some(length) if length >= 0 => usize::try_from(length).unwrap_or(usize::MAX),
        // array_slice() with a negative length leaves that many off the end.
        Some(length) => frames
            .len()
            .saturating_sub(usize::try_from(length.unsigned_abs()).unwrap_or(usize::MAX)),
    };
    let mut trace = Vec::new();
    for frame in frames.iter().take(length) {
        if let Some(file) = &frame.file {
            let file = strip_prefix(file, base_path);
            trace.push(Value::from(format!("{file}:{}", frame.line.unwrap_or(0))));
        } else {
            let mut call = frame.function.clone();
            if let Some(class) = &frame.class
                && !call.starts_with("{closure:")
            {
                if call.ends_with("\\{closure}") {
                    "{closure}".clone_into(&mut call);
                }
                call = format!(
                    "{}{}{call}",
                    utils::get_class_name(class),
                    frame.call_type.as_deref().unwrap_or("::")
                );
            }
            let mut call = strip_anonymous_site(&call);
            if !base_path.is_empty() {
                call = call.replacen(base_path, "", 1);
            }
            trace.push(Value::from(format!("internal[{call}]:0")));
        }
    }
    if !trace.is_empty() {
        data.insert("trace", Value::Array(PhpArray::list(trace)));
    }
    if let Some(previous) = e.previous() {
        data.insert("previous", this.normalize_exception(previous, depth + 1)?);
    }
    Ok(data)
}

/// `preg_replace('{^'.preg_quote($basePath).'}', '', $file)`.
pub fn strip_prefix<'a>(file: &'a str, base_path: &str) -> &'a str {
    if base_path.is_empty() {
        return file;
    }
    file.strip_prefix(base_path).unwrap_or(file)
}

/// `preg_replace('{@anonymous\x00.*?\$[0-9a-f]++(?=::|$)}s', '@anonymous',
/// $call)`: an anonymous class name without its declaration site.
fn strip_anonymous_site(call: &str) -> String {
    let mut out = String::with_capacity(call.len());
    let mut rest = call;
    while let Some(start) = rest.find("@anonymous\0") {
        let after = &rest[start + "@anonymous\0".len()..];
        // The shortest `.*?\$[0-9a-f]+` that ends before `::` or the end.
        let mut found = None;
        for (dollar, _) in after.match_indices('$') {
            let hex = &after[dollar + 1..];
            let digits = hex
                .find(|c: char| !matches!(c, '0'..='9' | 'a'..='f'))
                .unwrap_or(hex.len());
            if digits > 0 && (hex[digits..].is_empty() || hex[digits..].starts_with("::")) {
                found = Some(dollar + 1 + digits);
                break;
            }
        }
        if let Some(end) = found {
            out.push_str(&rest[..start]);
            out.push_str("@anonymous");
            rest = &after[end..];
        } else {
            out.push_str(&rest[..start + "@anonymous\0".len()]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}
