//! `Utils`: class names, stream paths, JSON encoding with Monolog's
//! defaults and its repair of text that is not UTF-8, `php.ini` byte
//! sizes, and the record summary that exceptions carry.
//!
//! `getSensitiveParameterNames()` reads PHP attributes through
//! reflection; here a class declares its `#[\SensitiveParameter]`
//! constructor parameters with [`declare_sensitive_parameters`].
//!
//! Upstream: monolog/monolog src/Monolog/Utils.php

use std::any::Any;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::{env, str};

use php2rs_compatibility_tools::value::json::{
    self, EncodeFailure, JSON_INVALID_UTF8_SUBSTITUTE, JSON_PARTIAL_OUTPUT_ON_ERROR,
    JSON_PRESERVE_ZERO_FRACTION, JSON_THROW_ON_ERROR, JSON_UNESCAPED_SLASHES,
    JSON_UNESCAPED_UNICODE, JsonError,
};
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpObject, PhpString, Thrown, Value, numeric,
};

use crate::formatter::FormatterInterface;
use crate::shared::lock;
use crate::{LogRecord, SharedFormatter};

/// `Utils::DEFAULT_JSON_FLAGS`.
pub const DEFAULT_JSON_FLAGS: i64 = JSON_UNESCAPED_SLASHES
    | JSON_UNESCAPED_UNICODE
    | JSON_PRESERVE_ZERO_FRACTION
    | JSON_INVALID_UTF8_SUBSTITUTE
    | JSON_PARTIAL_OUTPUT_ON_ERROR;

/// `json_encode()`'s default `$depth`.
const JSON_DEPTH: usize = 512;

/// `Utils::getClassName($class)`: an anonymous class name without its
/// declaration site.
///
/// `Parent@anonymous\0/path...` is shown as `Parent@anonymous`. PHP
/// names the parent class when there is one; here the name before
/// `@anonymous` stands for it.
pub fn get_class_name(class: &str) -> &str {
    class
        .find("@anonymous\0")
        .map_or(class, |position| &class[..position + 10])
}

/// `Utils::getClass($object)`: the object's class, without the
/// declaration site of an anonymous class.
pub fn get_class(object: &dyn PhpObject) -> &str {
    get_class_name(object.class())
}

/// `array_merge($a, $b)`: the elements of both arrays, in order;
/// integer keys are numbered again from 0, and a string key of `b`
/// replaces the same key of `a`.
pub fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    let mut next = 0;
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                merged.insert(next, value.clone());
                next += 1;
            }
            Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    merged
}

/// `strtr($string, $replacements)`: at each position the longest key
/// that matches is replaced, and replaced text is not searched again.
/// Empty keys are ignored.
pub fn strtr(string: &[u8], replacements: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut pairs: Vec<&(Vec<u8>, Vec<u8>)> = replacements
        .iter()
        .filter(|(key, _)| !key.is_empty())
        .collect();
    if pairs.is_empty() {
        return string.to_vec();
    }
    pairs.sort_by_key(|pair| Reverse(pair.0.len()));
    let mut result = Vec::with_capacity(string.len());
    let mut position = 0;
    while position < string.len() {
        let rest = &string[position..];
        if let Some((key, value)) = pairs
            .iter()
            .map(|pair| (&pair.0, &pair.1))
            .find(|(key, _)| rest.starts_with(key))
        {
            result.extend_from_slice(value);
            position += key.len();
        } else {
            result.push(string[position]);
            position += 1;
        }
    }
    result
}

/// `Utils::substr($string, $start, $length)`: `mb_strcut()`, which never
/// cuts a UTF-8 character in two (mbstring is loaded in the oracle).
pub fn substr(string: &[u8], start: usize, length: Option<usize>) -> &[u8] {
    let start = start.min(string.len());
    // mb_strcut() moves the start back to a character boundary.
    let mut from = start;
    while from > 0 && from < string.len() && is_continuation(string[from]) {
        from -= 1;
    }
    let end = length.map_or(string.len(), |length| {
        start.saturating_add(length).min(string.len())
    });
    let mut to = end.max(from);
    while to > from && to < string.len() && is_continuation(string[to]) {
        to -= 1;
    }
    &string[from..to]
}

const fn is_continuation(byte: u8) -> bool {
    byte & 0xc0 == 0x80
}

/// `Utils::canonicalizePath($streamUrl)`: a relative file path becomes
/// absolute (from the current directory); URLs with another scheme stay
/// as they are.
pub fn canonicalize_path(stream_url: &str) -> String {
    let (prefix, url) = stream_url
        .strip_prefix("file://")
        .map_or(("", stream_url), |rest| ("file://", rest));
    if url.contains("://") {
        return url.to_owned();
    }
    let bytes = url.as_bytes();
    if bytes.first() == Some(&b'/') || bytes.get(1) == Some(&b':') || url.starts_with("\\\\") {
        return format!("{prefix}{url}");
    }
    let cwd =
        env::current_dir().map_or_else(|_| String::new(), |dir| dir.to_string_lossy().into_owned());
    format!("{prefix}{cwd}/{url}")
}

/// `Utils::jsonEncode($data, $encodeFlags, $ignoreErrors)`.
///
/// `None` flags are [`DEFAULT_JSON_FLAGS`]. With `ignore_errors`, a
/// failure gives `null`; otherwise text that is not UTF-8 is repaired as
/// Latin-9 and encoded again, and any other error is a
/// `RuntimeException`.
pub fn json_encode(
    data: &Value,
    flags: Option<i64>,
    ignore_errors: bool,
) -> Result<String, Thrown> {
    let flags = flags.unwrap_or(DEFAULT_JSON_FLAGS);
    let encoded = encode(data, flags)?;
    if let Some(json) = encoded.0 {
        return Ok(json);
    }
    if ignore_errors {
        return Ok("null".to_owned());
    }
    handle_json_error(encoded.1, data, None)
}

/// `json_encode($data, $flags)` without `JSON_THROW_ON_ERROR`: the text
/// or `false` (`None`) with the error. What a `jsonSerialize()` throws
/// goes on.
fn encode(data: &Value, flags: i64) -> Result<(Option<String>, Option<JsonError>), Thrown> {
    match json::encode(data, flags & !JSON_THROW_ON_ERROR, JSON_DEPTH) {
        Ok(encoded) => Ok((encoded.json, encoded.error)),
        Err(EncodeFailure::Thrown(thrown)) => Err(thrown),
        Err(EncodeFailure::Json { error, .. }) => Ok((None, Some(error))),
    }
}

/// `Utils::handleJsonError($code, $data, $encodeFlags)`: after a UTF-8
/// error, repairs the strings of `data` and encodes it again.
pub fn handle_json_error(
    code: Option<JsonError>,
    data: &Value,
    flags: Option<i64>,
) -> Result<String, Thrown> {
    if code != Some(JsonError::Utf8) {
        return Err(encode_error(code, data));
    }
    let cleaned = match data {
        Value::String(_) | Value::Array(_) => clean_utf8_recursive(data),
        _ => return Err(encode_error(code, data)),
    };
    let (json, error) = encode(&cleaned, flags.unwrap_or(DEFAULT_JSON_FLAGS))?;
    json.ok_or_else(|| encode_error(error, &cleaned))
}

/// `array_walk_recursive($data, 'detectAndCleanUtf8')`, or the call on
/// one value.
fn clean_utf8_recursive(data: &Value) -> Value {
    match data {
        Value::Array(array) => {
            let mut cleaned = PhpArray::new();
            for (key, value) in array.iter() {
                cleaned.insert(key.clone(), clean_utf8_recursive(value));
            }
            Value::Array(cleaned)
        }
        other => detect_and_clean_utf8(other),
    }
}

/// `throwEncodeError($code, $data)`.
fn encode_error(code: Option<JsonError>, data: &Value) -> Thrown {
    let message = match code {
        Some(JsonError::Depth) => "Maximum stack depth exceeded",
        Some(JsonError::StateMismatch) => "Underflow or the modes mismatch",
        Some(JsonError::CtrlChar) => "Unexpected control character found",
        Some(JsonError::Utf8) => "Malformed UTF-8 characters, possibly incorrectly encoded",
        _ => "Unknown error",
    };
    Thrown::new(
        "RuntimeException",
        format!(
            "JSON encoding failed: {message}. Encoding: {}",
            String::from_utf8_lossy(&var_export(data))
        ),
        0,
    )
}

/// `detectAndCleanUtf8($data)`: a string that is not UTF-8 has each run
/// of bytes 0x80-0xFF read as ISO-8859-1, then the eight characters
/// where ISO-8859-15 differs replaced. Other values are kept.
pub fn detect_and_clean_utf8(data: &Value) -> Value {
    let Value::String(string) = data else {
        return data.clone();
    };
    let bytes = string.as_bytes();
    if str::from_utf8(bytes).is_ok() {
        return data.clone();
    }
    let mut text = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        // Bytes below 0x80 are ASCII; the others are ISO-8859-1.
        text.push(char::from(byte));
    }
    for (latin1, latin9) in [
        ('¤', '€'),
        ('¦', 'Š'),
        ('¨', 'š'),
        ('´', 'Ž'),
        ('¸', 'ž'),
        ('¼', 'Œ'),
        ('½', 'œ'),
        ('¾', 'Ÿ'),
    ] {
        text = text.replace(latin1, &latin9.to_string());
    }
    Value::String(text.into())
}

/// `Utils::expandIniShorthandBytes($val)`: a `php.ini` size (`128M`) in
/// bytes; `None` is PHP's `false`. A negative number is kept as it is.
pub fn expand_ini_shorthand_bytes(value: Option<&str>) -> Option<i64> {
    let value = value?;
    let int = numeric::string_to_int(value.as_bytes());
    if int < 0 {
        return Some(int);
    }
    // /^\s*(?<val>\d+)(?:\.\d+)?\s*(?<unit>[gmk]?)\s*$/i
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c');
    let rest = value.trim_start_matches(is_space);
    let digits_end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    if digits_end == 0 {
        return None;
    }
    let (digits, mut rest) = rest.split_at(digits_end);
    if let Some(fraction) = rest.strip_prefix('.') {
        let end = fraction
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(fraction.len());
        if end == 0 {
            return None;
        }
        rest = &fraction[end..];
    }
    let rest = rest.trim_start_matches(is_space);
    let (unit, rest) = match rest.chars().next() {
        Some(c @ ('g' | 'G' | 'm' | 'M' | 'k' | 'K')) => (Some(c.to_ascii_lowercase()), &rest[1..]),
        _ => (None, rest),
    };
    if !rest.trim_start_matches(is_space).is_empty() {
        return None;
    }
    let mut bytes = numeric::string_to_int(digits.as_bytes());
    let shifts = match unit {
        Some('g') => 3,
        Some('m') => 2,
        Some('k') => 1,
        _ => 0,
    };
    for _ in 0..shifts {
        bytes = bytes.wrapping_mul(1024);
    }
    Some(bytes)
}

/// `Utils::getRecordMessageForException($record)`: the record's message,
/// context and extra, appended to the message of an exception thrown
/// while it was written.
pub fn get_record_message_for_exception(record: &LogRecord) -> String {
    let mut context = String::new();
    let mut extra = String::new();
    let throw = |data: &PhpArray| -> Option<String> {
        json::encode(&Value::Array(data.clone()), JSON_THROW_ON_ERROR, JSON_DEPTH)
            .ok()
            .and_then(|encoded| encoded.json)
    };
    // One try block: a failure keeps what was built before it.
    'json: {
        if !record.context.is_empty() {
            let Some(json) = throw(&record.context) else {
                break 'json;
            };
            context = format!("\nContext: {json}");
        }
        if !record.extra.is_empty() {
            let Some(json) = throw(&record.extra) else {
                break 'json;
            };
            extra = format!("\nExtra: {json}");
        }
    }
    format!(
        "\nThe exception occurred while attempting to log: {}{context}{extra}",
        record.message
    )
}

/// `var_export($value, true)`, for the values Monolog's error messages
/// show: scalars, arrays and objects (as `\Class::__set_state(array(...))`).
pub fn var_export(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    export(value, 0, &mut out);
    out
}

fn export(value: &Value, indent: usize, out: &mut Vec<u8>) {
    match value {
        Value::Null | Value::Resource(_) => out.extend_from_slice(b"NULL"),
        Value::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        Value::Int(i) => out.extend_from_slice(i.to_string().as_bytes()),
        Value::Float(f) => out.extend_from_slice(numeric::var_export_float(*f).as_bytes()),
        Value::String(s) => export_string(s, out),
        Value::Array(array) => {
            out.extend_from_slice(b"array (\n");
            export_entries(array, indent, out);
            out.extend_from_slice(" ".repeat(indent).as_bytes());
            out.push(b')');
        }
        Value::Object(object) => {
            out.push(b'\\');
            out.extend_from_slice(object.class().as_bytes());
            out.extend_from_slice(b"::__set_state(array(\n");
            export_entries(&object.properties(), indent, out);
            out.extend_from_slice(" ".repeat(indent).as_bytes());
            out.extend_from_slice(b"))");
        }
    }
}

fn export_entries(array: &PhpArray, indent: usize, out: &mut Vec<u8>) {
    let pad = " ".repeat(indent + 2);
    for (key, value) in array.iter() {
        out.extend_from_slice(pad.as_bytes());
        match key.as_int() {
            Some(i) => out.extend_from_slice(i.to_string().as_bytes()),
            None => export_string(&PhpString::from(key.bytes().into_owned()), out),
        }
        out.extend_from_slice(b" => ");
        if matches!(value, Value::Array(_) | Value::Object(_)) {
            out.push(b'\n');
            out.extend_from_slice(pad.as_bytes());
        }
        export(value, indent + 2, out);
        out.extend_from_slice(b",\n");
    }
}

fn export_string(s: &PhpString, out: &mut Vec<u8>) {
    out.push(b'\'');
    for &byte in s.as_bytes() {
        match byte {
            b'\'' | b'\\' => out.extend_from_slice(&[b'\\', byte]),
            0 => out.extend_from_slice(b"' . \"\\0\" . '"),
            _ => out.push(byte),
        }
    }
    out.push(b'\'');
}

/// `htmlspecialchars($string, ENT_NOQUOTES | ENT_SUBSTITUTE, 'UTF-8')`.
///
/// An invalid sequence becomes one U+FFFD. It has as many bytes as its
/// first byte asks for, up to the next ASCII or first byte (seen in PHP 8.4
/// with every mix of such bytes).
pub fn htmlspecialchars_noquotes(string: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(string.len());
    let mut rest = string;
    while let Some(&first) = rest.first() {
        let length = match first {
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 => 4,
            _ => 1,
        };
        let character = rest
            .get(..length)
            .filter(|bytes| str::from_utf8(bytes).is_ok());
        match character {
            Some(b"&") => out.extend_from_slice(b"&amp;"),
            Some(b"<") => out.extend_from_slice(b"&lt;"),
            Some(b">") => out.extend_from_slice(b"&gt;"),
            Some(bytes) => out.extend_from_slice(bytes),
            None => out.extend_from_slice("\u{FFFD}".as_bytes()),
        }
        let taken = if character.is_some() {
            length
        } else {
            rest.iter()
                .take(length)
                .skip(1)
                .take_while(|&&byte| !matches!(byte, 0..=0x7F | 0xC2..=0xF4))
                .count()
                + 1
        };
        rest = &rest[taken..];
    }
    out
}

/// `ReflectionProperty::getValue($object)` for one property, private ones
/// included: `None` when it is not initialized.
pub type PropertyReader = fn(&dyn PhpObject, &str) -> Option<Value>;

/// The constructor parameters a class marks `#[\SensitiveParameter]`, and
/// how to read the properties of the same names.
#[derive(Clone)]
struct SensitiveParameters {
    names: Vec<String>,
    reader: PropertyReader,
}

/// The classes that declared sensitive parameters.
static SENSITIVE_PARAMETERS: LazyLock<Mutex<HashMap<String, SensitiveParameters>>> =
    LazyLock::new(|| {
        let mut classes = HashMap::new();
        classes.insert(
            SensitiveParameterValue::CLASS.to_owned(),
            SensitiveParameters {
                names: Vec::new(),
                reader: SensitiveParameterValue::read,
            },
        );
        Mutex::new(classes)
    });

/// Declares the `#[\SensitiveParameter]` constructor parameters of
/// `class`.
///
/// `names` are in order, and `reader` reads the properties of the same
/// names. A class that inherits its constructor declares its parent's
/// parameters.
pub fn declare_sensitive_parameters(class: &str, names: &[&str], reader: PropertyReader) {
    lock(&SENSITIVE_PARAMETERS).insert(
        class.to_owned(),
        SensitiveParameters {
            names: names.iter().map(|&name| name.to_owned()).collect(),
            reader,
        },
    );
}

/// `Utils::getSensitiveParameterNames($class)`: the names of the
/// constructor parameters marked `#[\SensitiveParameter]`; none for a
/// class that declared none.
pub fn get_sensitive_parameter_names(class: &str) -> Vec<String> {
    lock(&SENSITIVE_PARAMETERS)
        .get(class)
        .map_or_else(Vec::new, |parameters| parameters.names.clone())
}

/// The initialized properties of `object` that match its sensitive
/// constructor parameters, and `value` for a `SensitiveParameterValue`.
pub(crate) fn sensitive_property_values(object: &dyn PhpObject) -> Vec<Value> {
    let Some(parameters) = lock(&SENSITIVE_PARAMETERS).get(object.class()).cloned() else {
        return Vec::new();
    };
    let mut names = parameters.names;
    if object.class() == SensitiveParameterValue::CLASS {
        names.push("value".to_owned());
    }
    names
        .iter()
        .filter_map(|name| (parameters.reader)(object, name))
        .collect()
}

/// `SensitiveParameterValue`: PHP 8.2's wrapper of the arguments it hides
/// from stack traces. Its value is private.
#[derive(Debug, Clone, PartialEq)]
pub struct SensitiveParameterValue(Value);

impl SensitiveParameterValue {
    /// The class name.
    pub const CLASS: &str = "SensitiveParameterValue";

    /// `new \SensitiveParameterValue($value)`.
    pub fn object(value: Value) -> Value {
        Value::new_object(Self(value))
    }

    /// The private `value` property.
    fn read(object: &dyn PhpObject, name: &str) -> Option<Value> {
        let object: &dyn Any = object;
        object
            .downcast_ref::<Self>()
            .filter(|_| name == "value")
            .map(|wrapper| wrapper.0.clone())
    }
}

impl PhpObject for SensitiveParameterValue {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// How many wrappers [`unwrap_formatter`] looks through.
const MAX_UNWRAP: usize = 10;

/// `Utils::unwrapFormatter($formatter)`: the formatter that does the
/// work, through the decorators that wrap it (at most 10, in case one
/// wraps itself).
pub fn unwrap_formatter(formatter: &SharedFormatter) -> SharedFormatter {
    let mut formatter = SharedFormatter::clone(formatter);
    for _ in 0..MAX_UNWRAP {
        let Some(wrapped) = FormatterInterface::get_wrapped_formatter(&*formatter) else {
            break;
        };
        formatter = wrapped;
    }
    formatter
}
