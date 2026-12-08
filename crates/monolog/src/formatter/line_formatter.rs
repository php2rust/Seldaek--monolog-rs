//! `LineFormatter`: one line of text per record, from a format with
//! `%placeholders%`.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/LineFormatter.php

use std::fmt::{self, Write};
use std::path::MAIN_SEPARATOR;
#[expect(
    clippy::disallowed_types,
    reason = "a PHP Closure is a handle: copies of the formatter share it"
)]
use std::sync::Arc;

use php_value::{PhpObject as _, Thrown, Value, string};

use super::FormatterInterface;
use super::normalizer_formatter::{self, Normalize, NormalizerFormatter};
use crate::throwable::ThrowableObject;
use crate::{LogRecord, utils};

/// The closure `includeStacktraces()` takes: it maps each trace line,
/// and a `None` drops the line.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP Closure is a handle: copies of the formatter share it"
)]
pub type StacktracesParser = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// `LineFormatter`: records as lines, with the context and extra data as
/// JSON.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per PHP option; each is independent of the others"
)]
pub struct LineFormatter {
    normalizer: NormalizerFormatter,
    format: String,
    allow_inline_line_breaks: bool,
    ignore_empty_context_and_extra: bool,
    include_stacktraces: bool,
    max_level_name_length: Option<usize>,
    indent_stacktraces: String,
    stacktraces_parser: Option<StacktracesParser>,
    base_path: String,
}

impl Default for LineFormatter {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl fmt::Debug for LineFormatter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LineFormatter")
            .field("format", &self.format)
            .field("normalizer", &self.normalizer)
            .finish_non_exhaustive()
    }
}

impl LineFormatter {
    /// `LineFormatter::SIMPLE_FORMAT`.
    pub const SIMPLE_FORMAT: &'static str =
        "[%datetime%] %channel%.%level_name%: %message% %context% %extra%\n";

    /// `new LineFormatter($format, $dateFormat)`: `None` is
    /// [`Self::SIMPLE_FORMAT`] and `NormalizerFormatter::SIMPLE_DATE`. The
    /// constructor's three flags are the methods
    /// [`Self::allow_inline_line_breaks`],
    /// [`Self::ignore_empty_context_and_extra`] and
    /// [`Self::include_stacktraces`].
    pub fn new(format: Option<&str>, date_format: Option<&str>) -> Self {
        Self {
            normalizer: NormalizerFormatter::new(date_format),
            format: format.unwrap_or(Self::SIMPLE_FORMAT).to_owned(),
            allow_inline_line_breaks: false,
            ignore_empty_context_and_extra: false,
            include_stacktraces: false,
            max_level_name_length: None,
            indent_stacktraces: String::new(),
            stacktraces_parser: None,
            base_path: String::new(),
        }
    }

    /// The normalizer settings (`NormalizerFormatter`'s methods).
    pub const fn normalizer_mut(&mut self) -> &mut NormalizerFormatter {
        &mut self.normalizer
    }

    /// `setBasePath($path)`: a prefix removed from exception file paths
    /// and stack traces.
    pub fn set_base_path(&mut self, path: &str) -> &mut Self {
        self.base_path = normalizer_formatter::with_separator(path);
        self
    }

    /// `includeStacktraces($include, $parser)`. Including them also
    /// allows inline line breaks.
    pub fn include_stacktraces(
        &mut self,
        include: bool,
        parser: Option<StacktracesParser>,
    ) -> &mut Self {
        self.include_stacktraces = include;
        if include {
            self.allow_inline_line_breaks = true;
            self.stacktraces_parser = parser;
        }
        self
    }

    /// `indentStacktraces($indent)`.
    pub fn indent_stacktraces(&mut self, indent: &str) -> &mut Self {
        indent.clone_into(&mut self.indent_stacktraces);
        self
    }

    /// `allowInlineLineBreaks($allow)`.
    pub const fn allow_inline_line_breaks(&mut self, allow: bool) -> &mut Self {
        self.allow_inline_line_breaks = allow;
        self
    }

    /// `ignoreEmptyContextAndExtra($ignore)`.
    pub const fn ignore_empty_context_and_extra(&mut self, ignore: bool) -> &mut Self {
        self.ignore_empty_context_and_extra = ignore;
        self
    }

    /// `setMaxLevelNameLength($maxLevelNameLength)`.
    pub const fn set_max_level_name_length(&mut self, length: Option<usize>) -> &mut Self {
        self.max_level_name_length = length;
        self
    }

    /// `format($record)` as a string.
    pub fn format_line(&self, record: &LogRecord) -> Result<String, Thrown> {
        let mut vars = normalizer_formatter::normalize_record(self, record)?;
        if let Some(length) = self.max_level_name_length {
            let name = vars
                .get(&"level_name".into())
                .and_then(Value::as_string)
                .map_or_else(Vec::new, |name| {
                    name.as_bytes()[..length.min(name.len())].to_vec()
                });
            vars.insert("level_name", Value::String(name.into()));
        }
        let mut output = self.format.clone();
        for section in ["extra", "context"] {
            let Some(Value::Array(values)) = vars.get(&section.into()).cloned() else {
                continue;
            };
            let mut kept = values.clone();
            for (key, value) in values.iter() {
                let placeholder = format!("%{section}.{}%", String::from_utf8_lossy(&key.bytes()));
                if output.contains(&placeholder) {
                    output = output.replace(&placeholder, &self.stringify(value)?);
                    kept.remove(key);
                }
            }
            vars.insert(section, Value::Array(kept));
        }
        if self.ignore_empty_context_and_extra {
            for section in ["context", "extra"] {
                let empty = matches!(
                    vars.get(&section.into()),
                    Some(Value::Array(values)) if values.is_empty()
                );
                if empty {
                    vars.remove(&section.into());
                    output = output.replace(&format!("%{section}%"), "");
                }
            }
        }
        for (key, value) in vars.iter() {
            let placeholder = format!("%{}%", String::from_utf8_lossy(&key.bytes()));
            if output.contains(&placeholder) {
                output = output.replace(&placeholder, &self.stringify(value)?);
            }
        }
        if output.contains('%') {
            output = remove_unused_placeholders(&output);
        }
        Ok(output)
    }

    /// `stringify($value)`: the value as text, its line breaks replaced
    /// unless they are allowed.
    pub fn stringify(&self, value: &Value) -> Result<String, Thrown> {
        Ok(self.replace_newlines(self.convert_to_string(value)?))
    }

    /// `convertToString($data)`.
    fn convert_to_string(&self, data: &Value) -> Result<String, Thrown> {
        match data {
            Value::Null => Ok("NULL".to_owned()),
            Value::Bool(b) => Ok(if *b { "true" } else { "false" }.to_owned()),
            Value::Int(_) | Value::Float(_) | Value::String(_) => Ok(data
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())),
            _ => self.normalizer.to_json(data, true),
        }
    }

    /// `replaceNewlines($str)`.
    fn replace_newlines(&self, string: String) -> String {
        if self.allow_inline_line_breaks {
            if string.starts_with('{') || string.starts_with('[') {
                return unescape_newlines(&string);
            }
            return string;
        }
        string.replace("\r\n", " ").replace(['\r', '\n'], " ")
    }

    /// `formatException($e)`.
    fn format_exception(&self, e: &ThrowableObject) -> String {
        let mut string = format!(
            "[object] ({}(code: {}",
            utils::get_class_name(e.class()),
            e.code()
        );
        if e.instance_of("SoapFault") {
            for (name, value) in
                normalizer_formatter::soap_fault_fields(&self.normalizer, e).unwrap_or_default()
            {
                let value = value.to_php_string().unwrap_or_default();
                let _ = write!(string, " {name}: {}", value.to_string_lossy());
            }
        }
        let file = normalizer_formatter::strip_prefix(e.file(), &self.base_path);
        let _ = write!(
            string,
            "): {} at {}:{})",
            e.message(),
            file.replace(MAIN_SEPARATOR, "/"),
            e.line()
        );
        if self.include_stacktraces {
            string.push_str(&self.stacktraces(e));
        }
        string
    }

    /// `stacktracesParser($e)`: the trace, under a `[stacktrace]` line.
    fn stacktraces(&self, e: &ThrowableObject) -> String {
        let mut trace = e.trace_as_string();
        if !self.base_path.is_empty() {
            trace = trace
                .split('\n')
                .map(|line| strip_frame_base_path(line, &self.base_path))
                .collect::<Vec<_>>()
                .join("\n");
        }
        if let Some(parser) = &self.stacktraces_parser {
            trace = trace
                .split('\n')
                .filter_map(|line| parser(line))
                .filter(|line| !line.trim().is_empty())
                .collect::<Vec<_>>()
                .join("\n");
        }
        if !self.indent_stacktraces.is_empty() {
            trace = trace.replace('\n', &format!("\n{}", self.indent_stacktraces));
        }
        if string::trim(trace.as_bytes()).is_empty() {
            return String::new();
        }
        let indent = &self.indent_stacktraces;
        format!(
            "\n{indent}[stacktrace]\n{indent}{}\n",
            trace.replace(MAIN_SEPARATOR, "/")
        )
    }
}

impl Normalize for LineFormatter {
    fn normalizer(&self) -> &NormalizerFormatter {
        &self.normalizer
    }

    fn normalize(&self, data: &Value, depth: i64) -> Result<Value, Thrown> {
        normalizer_formatter::normalize(self, data, depth)
    }

    /// `normalizeException()`: the exception and its previous ones as one
    /// string.
    fn normalize_exception(&self, e: &ThrowableObject, depth: i64) -> Result<Value, Thrown> {
        let mut string = self.format_exception(e);
        let mut depth = depth;
        let mut previous = e.previous();
        while let Some(exception) = previous {
            depth += 1;
            if depth > self.normalizer.get_max_normalize_depth() {
                let _ = write!(
                    string,
                    "\n[previous exception] Over {} levels deep, aborting normalization",
                    self.normalizer.get_max_normalize_depth()
                );
                break;
            }
            string.push_str("\n[previous exception] ");
            string.push_str(&self.format_exception(exception));
            previous = exception.previous();
        }
        Ok(string.into())
    }
}

impl FormatterInterface for LineFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_line(record).map(Value::from)
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut message = String::new();
        for record in records {
            message.push_str(&self.format_line(record)?);
        }
        Ok(message.into())
    }
}

/// `preg_replace('/%(?:extra|context)\..+?%/', '', $output)`.
fn remove_unused_placeholders(output: &str) -> String {
    let mut out = String::with_capacity(output.len());
    let mut rest = output;
    while let Some(start) = rest.find('%') {
        let after = &rest[start + 1..];
        let name = ["extra.", "context."]
            .into_iter()
            .find(|prefix| after.starts_with(prefix));
        let end = name.and_then(|prefix| {
            let tail = &after[prefix.len()..];
            // `.+?%`: at least one character, then the nearest `%`
            // (`.` does not match a line break).
            let mut chars = tail.char_indices();
            let (_, first) = chars.next()?;
            if first == '\n' {
                return None;
            }
            for (index, c) in chars {
                if c == '\n' {
                    return None;
                }
                if c == '%' {
                    return Some(prefix.len() + index + 1);
                }
            }
            None
        });
        if let Some(end) = end {
            out.push_str(&rest[..start]);
            rest = &after[end..];
        } else {
            out.push_str(&rest[..=start]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// `preg_replace('/(?<!\\\\)\\\\[rn]/', "\n", $str)`: JSON's `\n` and
/// `\r` escapes as line breaks, unless the backslash is escaped.
fn unescape_newlines(string: &str) -> String {
    let bytes = string.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escape = bytes[index] == b'\\'
            && matches!(bytes.get(index + 1), Some(b'r' | b'n'))
            && (index == 0 || bytes[index - 1] != b'\\');
        if escape {
            out.push(b'\n');
            index += 2;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `preg_replace('{^(#\d+ )'.preg_quote($basePath).'}m', '$1', $line)`.
fn strip_frame_base_path(line: &str, base_path: &str) -> String {
    let Some(rest) = line.strip_prefix('#') else {
        return line.to_owned();
    };
    let digits = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    if digits == 0 {
        return line.to_owned();
    }
    let Some(path) = rest[digits..].strip_prefix(' ') else {
        return line.to_owned();
    };
    path.strip_prefix(base_path).map_or_else(
        || line.to_owned(),
        |stripped| format!("#{} {stripped}", &rest[..digits]),
    )
}
