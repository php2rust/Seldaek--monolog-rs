//! `BrowserConsoleHandler`: sends records to the browser's JavaScript
//! console, in a script at the end of the response.
//!
//! The records of all instances collect in one list, as in PHP's static
//! `$records`. A PHP static lives for one request, so the list is
//! thread-local: a server that handles a request on one thread keeps the
//! records of parallel visitors apart. PHP prints the script from a
//! shutdown function on a web request; a Rust server calls
//! [`BrowserConsoleHandler::send`] with its [`WebRequest`] on the thread of
//! the request, when the response body is complete.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/BrowserConsoleHandler.php

use std::cell::RefCell;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::json::JSON_HEX_TAG;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::web_request::WebRequest;
use crate::formatter::LineFormatter;
use crate::utils::{self, DEFAULT_JSON_FLAGS};
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, shared};

thread_local! {
    /// `static::$records`.
    static RECORDS: RefCell<Vec<LogRecord>> = const { RefCell::new(Vec::new()) };

    /// `handleCustomStyles()`'s `static $labels`: a label and its color.
    static LABELS: RefCell<Vec<(Vec<u8>, &'static str)>> = const { RefCell::new(Vec::new()) };
}

/// `handleCustomStyles()`'s `static $colors`.
const COLORS: [&str; 7] = ["blue", "green", "red", "magenta", "orange", "black", "grey"];

/// What the response is, from its `Content-Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResponseFormat {
    /// `FORMAT_HTML`.
    Html,
    /// `FORMAT_JS`.
    Js,
    /// `FORMAT_UNKNOWN`.
    Unknown,
}

/// `BrowserConsoleHandler`: sends records to the browser's JavaScript console,
/// in a script at the end of the response.
#[derive(Debug)]
pub struct BrowserConsoleHandler {
    base: AbstractHandler,
}

impl BrowserConsoleHandler {
    /// `new BrowserConsoleHandler($level, $bubble)`.
    pub fn new(level: impl Into<LevelSpec>, bubble: bool) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `BrowserConsoleHandler::send()`: writes the script for the
    /// collected records to the response, in a `<script>` element for
    /// HTML, and empties the list. A response that is neither HTML nor
    /// JavaScript gets nothing.
    pub fn send(request: &dyn WebRequest) -> Result<(), Thrown> {
        let format = Self::get_response_format(request);
        if format == ResponseFormat::Unknown {
            return Ok(());
        }
        if RECORDS.with_borrow(Vec::is_empty) {
            return Ok(());
        }
        let script = Self::generate_script()?;
        if format == ResponseFormat::Html {
            request.echo(format!("<script>{script}</script>").as_bytes());
        } else {
            request.echo(script.as_bytes());
        }
        Self::reset_static();
        Ok(())
    }

    /// `close()`: forgets the collected records.
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    fn close(&self) -> Result<(), Thrown> {
        Self::reset_static();
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
        Self::reset_static();
    }

    /// `resetStatic()`.
    pub fn reset_static() {
        RECORDS.with_borrow_mut(Vec::clear);
    }

    /// `getResponseFormat()`: from the first `Content-Type` header; HTML
    /// when there is none.
    fn get_response_format(request: &dyn WebRequest) -> ResponseFormat {
        for header in request.headers_list() {
            if starts_with_ignore_case(header.as_bytes(), b"content-type:") {
                return Self::get_response_format_from_content_type(header.as_bytes());
            }
        }
        ResponseFormat::Html
    }

    /// `getResponseFormatFromContentType($contentType)`.
    fn get_response_format_from_content_type(content_type: &[u8]) -> ResponseFormat {
        // This handler only works with HTML and javascript outputs.
        // text/javascript is obsolete in favour of application/javascript,
        // but still used.
        if contains_ignore_case(content_type, b"application/javascript")
            || contains_ignore_case(content_type, b"text/javascript")
        {
            return ResponseFormat::Js;
        }
        if contains_ignore_case(content_type, b"text/html") {
            return ResponseFormat::Html;
        }
        ResponseFormat::Unknown
    }

    /// `generateScript()`: the JavaScript for the collected records.
    pub fn generate_script() -> Result<String, Thrown> {
        let records = RECORDS.with_borrow(Clone::clone);
        let mut script = Vec::new();
        for record in &records {
            let context = dump("Context", &record.context)?;
            let extra = dump("Extra", &record.extra)?;
            let formatted = ops::to_string(&record.formatted)?;
            let styles = handle_styles(formatted.as_bytes())?;
            if context.is_empty() && extra.is_empty() {
                script.push(call_array(
                    get_console_method_for_level(record.level),
                    &styles,
                ));
            } else {
                script.push(call_array("groupCollapsed", &styles));
                script.extend(context);
                script.extend(extra);
                script.push(call_array("groupEnd", &[]));
            }
        }
        Ok(format!(
            "(function (c) {{if (c && c.groupCollapsed) {{\n{}\n}}}})(console);",
            script.join("\n")
        ))
    }
}

/// `stripos($haystack, $needle) === 0`.
fn starts_with_ignore_case(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.len() >= needle.len() && haystack[..needle.len()].eq_ignore_ascii_case(needle)
}

/// `stripos($haystack, $needle) !== false`.
fn contains_ignore_case(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}

/// `getConsoleMethodForLevel($level)`.
const fn get_console_method_for_level(level: Level) -> &'static str {
    match level {
        Level::Debug => "debug",
        Level::Info | Level::Notice => "info",
        Level::Warning => "warn",
        Level::Error | Level::Critical | Level::Alert | Level::Emergency => "error",
    }
}

/// A regular expression of this handler.
fn pattern(pattern: &[u8]) -> Result<Pcre, Thrown> {
    Pcre::new(pattern).map_err(|error| Thrown::new("RuntimeException", error.to_string(), 0))
}

/// `handleStyles($formatted)`: the `console` arguments that style each
/// `[[text]]{style}` part of the message.
fn handle_styles(formatted: &[u8]) -> Result<Vec<String>, Thrown> {
    let mut args = Vec::new();
    let mut format = b"%c".to_vec();
    format.extend_from_slice(formatted);
    let styled = pattern(br"/\[\[(.*?)\]\]\{([^}]*)\}/s")?;
    // preg_match_all(PREG_OFFSET_CAPTURE | PREG_SET_ORDER) on the
    // original text.
    let original = format.clone();
    let mut matches = Vec::new();
    let mut offset = 0;
    while offset <= original.len() {
        let Some(groups) = styled
            .captures_from(&original, offset)
            .map_err(|error| Thrown::new("RuntimeException", error.0, 0))?
        else {
            break;
        };
        let (Some(whole), Some(text), Some(style)) = (groups[0], groups[1], groups[2]) else {
            break;
        };
        matches.push((whole, text, style));
        offset = if whole.1 == whole.0 {
            whole.1 + 1
        } else {
            whole.1
        };
    }
    for (whole, text, style) in matches.into_iter().rev() {
        let text = &original[text.0..text.1];
        args.push(quote(b"font-weight: normal")?);
        args.push(quote(&handle_custom_styles(
            &original[style.0..style.1],
            text,
        )?)?);
        let pos = whole.0;
        let mut rebuilt = utils::substr(&format, 0, Some(pos)).to_vec();
        rebuilt.extend_from_slice(b"%c");
        rebuilt.extend_from_slice(text);
        rebuilt.extend_from_slice(b"%c");
        rebuilt.extend_from_slice(utils::substr(&format, pos + (whole.1 - whole.0), None));
        format = rebuilt;
    }
    args.push(quote(b"font-weight: normal")?);
    args.push(quote(&format)?);
    args.reverse();
    Ok(args)
}

/// `handleCustomStyles($style, $string)`: `macro: autolabel` becomes a
/// label with a background color that stays the same for the same text.
fn handle_custom_styles(style: &[u8], string: &[u8]) -> Result<Vec<u8>, Thrown> {
    let macros = pattern(br"/macro\s*:(.*?)(?:;|$)/")?;
    macros
        .replace_callback(style, |groups| {
            let name = groups.get(1).copied().flatten().unwrap_or_default();
            if name.trim_ascii() == b"autolabel" {
                // Format the string as a label with consistent auto
                // assigned background color.
                let color = LABELS.with_borrow_mut(|labels| {
                    if let Some((_, color)) =
                        labels.iter().find(|(label, _)| label.as_slice() == string)
                    {
                        *color
                    } else {
                        let color = COLORS[labels.len() % COLORS.len()];
                        labels.push((string.to_vec(), color));
                        color
                    }
                });
                return format!(
                    "background-color: {color}; color: white; border-radius: 3px; padding: 0 2px 0 2px"
                )
                .into_bytes();
            }
            name.to_vec()
        })
        .map_err(|error| {
            Thrown::new(
                "RuntimeException",
                format!("Failed to run preg_replace_callback: {}", error.0),
                0,
            )
        })
}

/// `dump($title, $dict)`: a `console.log()` per value that is not
/// `null`, after a bold title.
fn dump(title: &str, dict: &PhpArray) -> Result<Vec<String>, Thrown> {
    let mut script = Vec::new();
    let entries: Vec<_> = dict
        .iter()
        .filter(|(_, value)| !matches!(value, Value::Null))
        .collect();
    if entries.is_empty() {
        return Ok(script);
    }
    script.push(call_array(
        "log",
        &[
            quote(b"%c%s")?,
            quote(b"font-weight: bold")?,
            quote(title.as_bytes())?,
        ],
    ));
    for (key, value) in entries {
        let value = utils::json_encode(value, Some(DEFAULT_JSON_FLAGS | JSON_HEX_TAG), false)?;
        script.push(call_array(
            "log",
            &[quote(b"%s: %o")?, quote(&key.bytes())?, value],
        ));
    }
    Ok(script)
}

/// `quote($arg)`: a JSON string. `JSON_HEX_TAG` keeps a literal `<` out
/// of the output, so that a log message cannot break out of the
/// surrounding `<script>` element via `</script>` or `<!--<script>`.
/// `json_encode` also escapes `\r` and U+2028/U+2029, which would
/// otherwise terminate the JS string literal.
fn quote(arg: &[u8]) -> Result<String, Thrown> {
    utils::json_encode(
        &Value::String(PhpString::from(arg)),
        Some(DEFAULT_JSON_FLAGS | JSON_HEX_TAG),
        false,
    )
}

/// `call_array($method, $args)`: `c.method(args);`.
fn call_array(method: &str, args: &[String]) -> String {
    format!("c.{method}({});", args.join(", "))
}

impl AbstractProcessingHandler for BrowserConsoleHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(LineFormatter::new(
            Some("[[%channel%]]{macro: autolabel} [[%level_name%]]{font-weight: bold} %message%"),
            None,
        )))
    }

    /// `write($record)`: adds the record to the list. PHP also registers
    /// [`BrowserConsoleHandler::send`] as a shutdown function on a web
    /// request; the server calls it here.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        RECORDS.with_borrow_mut(|records| records.push(record));
        Ok(())
    }
}

processing_handler!(BrowserConsoleHandler, reset = reset_handler);
