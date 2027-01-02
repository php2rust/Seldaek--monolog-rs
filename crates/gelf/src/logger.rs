//! `Gelf\Logger`: a PSR-3 logger that publishes each record as a GELF
//! message.
//!
//! PSR-3's `log()` takes any level; php2rs-php-fig-log's [`LoggerInterface`] takes
//! the closed [`LogLevel`], so [`Logger::log_value`] is upstream's `log()`
//! with a PHP level (an int, a numeric string or a level name) and a PHP
//! context array, and it returns what the publisher throws. The
//! [`LoggerInterface`] methods call it and, as PSR-3 methods return
//! nothing, drop that error.
//!
//! The `exception` entry of a context is read through the methods of a
//! PHP exception object (`getMessage()`, `getCode()`, `getFile()`,
//! `getLine()`, `getTraceAsString()`, `getPrevious()`). A Rust error in
//! a php2rs-php-fig-log context (`ContextValue::Exception`) is an exception object
//! of class `Exception`, or of the class of a [`Thrown`], with its
//! `source()` chain as previous exceptions; it has no file, line or
//! trace.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Logger.php

#![expect(
    clippy::disallowed_types,
    reason = "the logger and its caller share a publisher object, as PHP objects are shared"
)]

use std::cmp::Reverse;
use std::error::Error;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{
    Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value, json, ops,
};
use php2rs_php_fig_log::{Context, ContextValue, LogLevel, LoggerInterface};

use crate::transport::UdpTransport;
use crate::{Message, Publisher, PublisherInterface};

/// A publisher shared by the logger and its callers.
pub type SharedPublisher = Arc<dyn PublisherInterface>;

/// `Logger`: a PSR-3 logger that publishes each record as a GELF message.
#[derive(Debug, Clone)]
pub struct Logger {
    publisher: SharedPublisher,
    default_context: PhpArray,
}

impl Logger {
    /// `new Logger($publisher, $defaultContext)`: without a publisher, a
    /// [`Publisher`] that sends over UDP to `127.0.0.1:12201`.
    pub fn new(
        publisher: Option<SharedPublisher>,
        default_context: PhpArray,
    ) -> Result<Self, Thrown> {
        // if no publisher is provided build a "default" publisher
        // which is logging via Gelf over UDP to localhost on the default port
        let publisher = match publisher {
            Some(publisher) => publisher,
            None => Arc::new(Publisher::new(
                Some(Arc::new(UdpTransport::new(
                    "",
                    0,
                    UdpTransport::CHUNK_SIZE_WAN,
                )?)),
                None,
            )),
        };
        Ok(Self {
            publisher,
            default_context,
        })
    }

    /// `log($level, $message, $context)`: publishes the message, with the
    /// data of an `exception` entry that is an `Exception`.
    pub fn log_value(
        &self,
        level: impl Into<Value>,
        message: impl Into<PhpString>,
        context: &PhpArray,
    ) -> Result<(), Thrown> {
        let mut message_obj = self.init_message(level.into(), &message.into(), context)?;

        // add exception data if present
        if let Some(Value::Object(exception)) = context.get(&Key::from("exception"))
            && exception.instance_of("Exception")
        {
            Self::init_exception_data(&mut message_obj, exception)?;
        }

        self.publisher.publish(&message_obj)
    }

    /// `getPublisher()`.
    pub fn get_publisher(&self) -> SharedPublisher {
        Arc::clone(&self.publisher)
    }

    /// `setPublisher($publisher)`.
    pub fn set_publisher(&mut self, publisher: SharedPublisher) {
        self.publisher = publisher;
    }

    /// `getDefaultContext()`.
    pub fn get_default_context(&self) -> PhpArray {
        self.default_context.clone()
    }

    /// `setDefaultContext($defaultContext)`.
    pub fn set_default_context(&mut self, default_context: PhpArray) {
        self.default_context = default_context;
    }

    /// `initMessage($level, $message, $context)`: the message with its
    /// placeholders replaced, the default context, then the context.
    fn init_message(
        &self,
        level: Value,
        message: &PhpString,
        context: &PhpArray,
    ) -> Result<Message, Thrown> {
        // assert that message is a string, and interpolate placeholders
        let context = Self::init_context(context)?;
        let message = Self::interpolate(message, &context)?;

        // create message object
        let mut message_obj = Message::new();
        message_obj.set_level(level)?;
        message_obj.set_short_message(Some(message));

        for (key, value) in self.default_context.iter() {
            message_obj.set_additional(&key_text(key), value.clone())?;
        }

        for (key, value) in context.iter() {
            message_obj.set_additional(&key_text(key), value.clone())?;
        }

        Ok(message_obj)
    }

    /// `initContext($context)`: strings, ints and floats as they are,
    /// arrays and booleans as JSON, objects as their string or
    /// `[object (Class)]`, null as `NULL`, other values as `[type]`.
    fn init_context(context: &PhpArray) -> Result<PhpArray, Thrown> {
        let mut converted = PhpArray::new();
        for (key, value) in context.iter() {
            let value = match value {
                // These types require no conversion
                Value::String(_) | Value::Int(_) | Value::Float(_) => value.clone(),
                Value::Array(_) | Value::Bool(_) => json::encode(value, 0, 512)
                    .ok()
                    .and_then(|encoded| encoded.json)
                    .map_or(Value::Bool(false), Value::from),
                Value::Object(object) => {
                    if object.is_stringable() {
                        Value::String(ops::to_string(value)?)
                    } else {
                        Value::from(format!("[object ({})]", object.class()))
                    }
                }
                Value::Null => Value::from("NULL"),
                Value::Resource(_) => Value::from("[resource]"),
            };
            converted.insert(key.clone(), value);
        }
        Ok(converted)
    }

    /// `initExceptionData($message, $exception)`: the line and file of the
    /// exception, and each exception of its chain in the full message.
    fn init_exception_data(message: &mut Message, exception: &Object) -> Result<(), Thrown> {
        message.set_additional("line", call(exception, "getLine")?)?;
        message.set_additional("file", call(exception, "getFile")?)?;

        let mut long_text = Vec::new();
        let mut exception = Some(Arc::clone(exception));
        while let Some(current) = exception {
            if !long_text.is_empty() {
                long_text.extend_from_slice(b"\n--\n\n");
            }
            long_text.extend_from_slice(current.class().as_bytes());
            long_text.extend_from_slice(b": ");
            long_text.extend_from_slice(ops::to_string(&call(&current, "getMessage")?)?.as_bytes());
            long_text.extend_from_slice(
                format!(" ({})\n\n", ops::to_int(&call(&current, "getCode")?)).as_bytes(),
            );
            long_text.extend_from_slice(
                ops::to_string(&call(&current, "getTraceAsString")?)?.as_bytes(),
            );
            long_text.push(b'\n');
            exception = match call(&current, "getPrevious")? {
                Value::Object(previous) => Some(previous),
                _ => None,
            };
        }

        message.set_full_message(Some(PhpString::new(long_text)));
        Ok(())
    }

    /// `interpolate($message, $context)`: each `{key}` replaced by its
    /// context value, as `strtr()` replaces.
    fn interpolate(message: &PhpString, context: &PhpArray) -> Result<PhpString, Thrown> {
        // build a replacement array with braces around the context keys
        let mut replace = Vec::new();
        for (key, value) in context.iter() {
            let key = format!("{{{}}}", key_text(key)).into_bytes();
            replace.push((key, ops::to_string(value)?.as_bytes().to_vec()));
        }

        // interpolate replacement values into the message and return
        Ok(PhpString::new(strtr(message.as_bytes(), &replace)))
    }
}

/// PSR-3: the level methods call [`Logger::log_value`]; what the
/// publisher throws is dropped, as PSR-3 methods return nothing.
impl LoggerInterface for Logger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        let _ = self.log_value(level.as_str(), message, &context_array(context));
    }
}

/// A php2rs-php-fig-log context as a PHP array; an `exception` entry becomes an
/// exception object.
fn context_array(context: Context) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in context {
        let value = match value {
            ContextValue::String(string) => Value::from(string),
            ContextValue::Exception(error) => Value::new_object(ErrorObject::from_error(&*error)),
            ContextValue::Value(value) => value,
        };
        array.insert(Key::from_bytes(key.as_bytes()), value);
    }
    array
}

/// A context key as the string PHP's `string` parameter gets.
fn key_text(key: &Key) -> String {
    match key {
        Key::Int(index) => index.to_string(),
        Key::Str(name) => name.to_string_lossy().into_owned(),
    }
}

/// `$exception->$method()`; an object without the method answers null.
fn call(object: &Object, method: &str) -> Result<Value, Thrown> {
    object.call_method(method, &[]).unwrap_or(Ok(Value::Null))
}

/// `strtr($string, $replacements)`: at each position the longest key
/// that matches is replaced, and replaced text is not searched again.
fn strtr(string: &[u8], replacements: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut pairs: Vec<&(Vec<u8>, Vec<u8>)> = replacements
        .iter()
        .filter(|(key, _)| !key.is_empty())
        .collect();
    pairs.sort_by_key(|pair| Reverse(pair.0.len()));
    let mut result = Vec::with_capacity(string.len());
    let mut position = 0;
    while position < string.len() {
        let rest = &string[position..];
        if let Some((key, value)) = pairs.iter().find(|(key, _)| rest.starts_with(key)) {
            result.extend_from_slice(value);
            position += key.len();
        } else {
            result.push(string[position]);
            position += 1;
        }
    }
    result
}

/// A Rust error as a PHP exception object.
#[derive(Debug, Clone)]
struct ErrorObject {
    class: String,
    message: PhpString,
    code: i64,
    previous: Option<Box<Self>>,
}

impl ErrorObject {
    fn from_error(error: &(dyn Error + 'static)) -> Self {
        let (class, message, code) = error.downcast_ref::<Thrown>().map_or_else(
            || ("Exception".to_owned(), error.to_string().into(), 0),
            |thrown| (thrown.class.clone(), thrown.message.clone(), thrown.code),
        );
        Self {
            class,
            message,
            code,
            previous: error
                .source()
                .map(|source| Box::new(Self::from_error(source))),
        }
    }

    /// Whether the class is an `Error` (`Error`, `TypeError`, ...) rather
    /// than an `Exception`.
    fn is_error(&self) -> bool {
        let name = self.class.rsplit('\\').next().unwrap_or_default();
        name.to_ascii_lowercase().ends_with("error")
    }
}

impl PhpObject for ErrorObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// `Exception::__toString()`.
    fn to_php_string(&self) -> Option<PhpString> {
        let mut text = Vec::new();
        let mut current = Some(self);
        let mut first = true;
        while let Some(exception) = current {
            if !first {
                text.extend_from_slice(b"\n\nNext ");
            }
            first = false;
            text.extend_from_slice(exception.class.as_bytes());
            if !exception.message.is_empty() {
                text.extend_from_slice(b": ");
                text.extend_from_slice(exception.message.as_bytes());
            }
            text.extend_from_slice(b" in :0\nStack trace:\n#0 {main}");
            current = exception.previous.as_deref();
        }
        Some(PhpString::new(text))
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case("Throwable")
            || class.eq_ignore_ascii_case(&self.class)
            || (class.eq_ignore_ascii_case("Exception") && !self.is_error())
            || (class.eq_ignore_ascii_case("Error") && self.is_error())
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => Value::String(self.message.clone()),
            "getcode" => Value::Int(self.code),
            "getfile" => "".into(),
            "getline" => Value::Int(0),
            "gettrace" => Value::Array(PhpArray::new()),
            "gettraceasstring" => "#0 {main}".into(),
            "getprevious" => self
                .previous
                .as_deref()
                .map_or(Value::Null, |previous| Value::new_object(previous.clone())),
            "__tostring" => Value::String(self.to_php_string().unwrap_or_default()),
            _ => return None,
        }))
    }
}
