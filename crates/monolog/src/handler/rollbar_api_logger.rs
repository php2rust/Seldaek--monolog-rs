//! A [`RollbarLogger`] that sends items to Rollbar's API.
//!
//! No maintained Rust crate sends to Rollbar (the `rollbar` crate has had
//! no release since 2020), so this is a small client of Rollbar's item
//! API (`POST <endpoint>item/` with an `X-Rollbar-Access-Token` header).
//! It builds the item as rollbar/rollbar 4.2.1's `RollbarLogger` does for
//! the calls the handler makes, checked against payloads recorded from it
//! (`oracle/recorders/rollbar_payload.php`): the message or the exception
//! trace (a trace chain with previous exceptions; frames oldest first, the
//! throw site last), and the context as `extra`, without null values.
//!
//! Differences from rollbar/rollbar: frames carry no argument values or
//! code context; an object in the context is only its class; `language`
//! is `rust`, the platform is the operating system's name, the server is
//! the host name, and the notifier is this crate; none of rollbar/rollbar's
//! other options (scrubbing, filters, person and request data, telemetry)
//! exist. As rollbar/rollbar's curl sender, a failed request is not an
//! error.
//!
//! Upstream: none

use std::env::consts::OS;
use std::fmt::{self, Write as _};
use std::mem;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::json::{self, JSON_PARTIAL_OUTPUT_ON_ERROR};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, ops};

use super::curl::{CurlRequest, SharedCurlClient};
use super::rollbar_handler::RollbarLogger;
use crate::shared::lock;
use crate::throwable::ThrowableObject;

/// rollbar/rollbar's default `endpoint`.
pub const DEFAULT_ENDPOINT: &str = "https://api.rollbar.com/api/1/";

/// The rollbar/rollbar configuration options that this logger reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbarConfig {
    /// `access_token`.
    pub access_token: String,
    /// `environment`; rollbar/rollbar's default is `production`.
    pub environment: String,
    /// `endpoint`: the API base URL, with a trailing slash.
    pub endpoint: String,
    /// `code_version`.
    pub code_version: String,
    /// `batched`: queue items until `flush()` or a full batch.
    pub batched: bool,
    /// `batch_size`.
    pub batch_size: usize,
}

impl RollbarConfig {
    /// The defaults of rollbar/rollbar, with an access token.
    pub fn new(access_token: impl Into<String>) -> Self {
        Self {
            access_token: access_token.into(),
            environment: "production".to_owned(),
            endpoint: DEFAULT_ENDPOINT.to_owned(),
            code_version: String::new(),
            batched: false,
            batch_size: 50,
        }
    }
}

/// Sends items to Rollbar's API with a curl client.
pub struct RollbarApiLogger {
    config: RollbarConfig,
    client: SharedCurlClient,
    queue: Mutex<Vec<String>>,
}

impl fmt::Debug for RollbarApiLogger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RollbarApiLogger")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl RollbarApiLogger {
    /// A logger for `config` that sends with `client`.
    pub fn new(config: RollbarConfig, client: SharedCurlClient) -> Self {
        Self {
            config,
            client,
            queue: Mutex::new(Vec::new()),
        }
    }

    /// The item that `log($level, $toLog, $context)` sends, before the
    /// fields that change from call to call (timestamp, platform, server,
    /// uuid, notifier).
    pub fn payload(
        &self,
        level: &str,
        to_log: &Value,
        context: &PhpArray,
    ) -> Result<PhpArray, Thrown> {
        let mut data = PhpArray::new();
        data.insert("environment", self.config.environment.as_str().into());
        data.insert("body", Value::Array(body(to_log, context)?));
        data.insert("level", level.to_ascii_lowercase().into());
        data.insert("code_version", self.config.code_version.as_str().into());
        data.insert("language", "rust".into());
        data.insert("custom", Value::Array(PhpArray::new()));
        let mut payload = PhpArray::new();
        payload.insert("data", Value::Array(data));
        payload.insert("access_token", self.config.access_token.as_str().into());
        Ok(payload)
    }

    /// The JSON text of a full item.
    fn encode(&self, level: &str, to_log: &Value, context: &PhpArray) -> Result<String, Thrown> {
        let mut payload = self.payload(level, to_log, context)?;
        if let Some(Value::Array(data)) = payload.get_mut(&Key::from("data")) {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_secs());
            data.insert(
                "timestamp",
                Value::Int(i64::try_from(now).unwrap_or(i64::MAX)),
            );
            data.insert("platform", OS.into());
            let mut server = PhpArray::new();
            server.insert(
                "host",
                gethostname::gethostname().to_string_lossy().as_ref().into(),
            );
            data.insert("server", Value::Array(server));
            data.insert("uuid", uuid_v4().into());
            let mut notifier = PhpArray::new();
            notifier.insert("name", env!("CARGO_PKG_NAME").into());
            notifier.insert("version", env!("CARGO_PKG_VERSION").into());
            data.insert("notifier", Value::Array(notifier));
        }
        Ok(
            json::encode(&Value::Array(payload), JSON_PARTIAL_OUTPUT_ON_ERROR, 512)
                .ok()
                .and_then(|encoded| encoded.json)
                .unwrap_or_default(),
        )
    }

    /// `CurlSender::send()`: the answer is not checked.
    fn send(&self, encoded: String) {
        let request = CurlRequest {
            url: format!("{}item/", self.config.endpoint),
            headers: vec![format!(
                "X-Rollbar-Access-Token: {}",
                self.config.access_token
            )],
            post_fields: encoded.into_bytes(),
        };
        let _ = self.client.exec(&request);
    }
}

impl RollbarLogger for RollbarApiLogger {
    fn log(&self, level: &str, to_log: &Value, context: &PhpArray) -> Result<(), Thrown> {
        let encoded = self.encode(level, to_log, context)?;
        if self.config.batched {
            let full = lock(&self.queue).len() >= self.config.batch_size;
            if full {
                self.flush()?;
            }
            lock(&self.queue).push(encoded);
        } else {
            self.send(encoded);
        }
        Ok(())
    }

    fn flush(&self) -> Result<(), Thrown> {
        let queue = mem::take(&mut *lock(&self.queue));
        for encoded in queue {
            self.send(encoded);
        }
        Ok(())
    }
}

/// `DataBuilder::getBody()` and `Body::serialize()`.
fn body(to_log: &Value, context: &PhpArray) -> Result<PhpArray, Thrown> {
    let mut body = PhpArray::new();
    let context_exception = context
        .get(&Key::from("exception"))
        .and_then(ThrowableObject::of);
    if let Some(exception) = context_exception {
        let message = match ThrowableObject::of(to_log) {
            Some(_) => None,
            None => Some(text(to_log)?),
        };
        exception_trace(&mut body, exception, message);
    } else if let Some(exception) = ThrowableObject::of(to_log) {
        exception_trace(&mut body, exception, None);
    } else {
        let mut message = PhpArray::new();
        message.insert("body", text(to_log)?.into());
        body.insert("message", Value::Array(message));
    }
    if !context.is_empty() {
        body.insert("extra", Value::Array(serialize(context)));
    }
    Ok(body)
}

/// `(string) $toLog`.
fn text(value: &Value) -> Result<String, Thrown> {
    Ok(ops::to_string(value)?.to_string_lossy().into_owned())
}

/// `DataBuilder::getExceptionTrace()`: a `trace`, or a `trace_chain`
/// with the previous exceptions.
fn exception_trace(body: &mut PhpArray, exception: &ThrowableObject, message: Option<String>) {
    let mut chain = vec![Value::Array(make_trace(exception, message))];
    let mut previous = exception.previous();
    while let Some(next) = previous {
        chain.push(Value::Array(make_trace(next, None)));
        previous = next.previous();
    }
    if chain.len() > 1 {
        body.insert("trace_chain", Value::Array(PhpArray::list(chain)));
    } else if let Some(trace) = chain.pop() {
        body.insert("trace", trace);
    }
}

/// `DataBuilder::makeTrace()`: the frames and the exception info. A
/// message given to `log()` is the exception message, and the
/// exception's own message is its description.
fn make_trace(exception: &ThrowableObject, message: Option<String>) -> PhpArray {
    let mut frames = vec![frame(Some(exception.file()), Some(exception.line()), None)];
    for info in exception.trace() {
        let method = info.class.as_ref().map_or_else(
            || info.function.clone(),
            |class| format!("{class}::{}", info.function),
        );
        frames.push(frame(info.file.as_deref(), info.line, Some(method)));
    }
    frames.reverse();
    let mut info = PhpArray::new();
    info.insert("class", exception.class().into());
    match message {
        Some(message) => {
            info.insert("message", message.into());
            info.insert("description", exception.message().into());
        }
        None => info.insert("message", exception.message().into()),
    }
    let mut trace = PhpArray::new();
    trace.insert("frames", Value::Array(PhpArray::list(frames)));
    trace.insert("exception", Value::Array(info));
    trace
}

/// A `Rollbar\Payload\Frame`, without its null fields.
fn frame(file: Option<&str>, line: Option<i64>, method: Option<String>) -> Value {
    let mut frame = PhpArray::new();
    if let Some(file) = file {
        frame.insert("filename", file.into());
    }
    if let Some(line) = line {
        frame.insert("lineno", Value::Int(line));
    }
    if let Some(method) = method {
        frame.insert("method", method.into());
    }
    Value::Array(frame)
}

/// `Utilities::serializeForRollbar()` with the custom key `extra`: null
/// values are left out (except under a key `extra`), arrays recursively,
/// and an object is its class.
fn serialize(array: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (key, value) in array.iter() {
        let value = match value {
            Value::Array(inner) => Value::Array(serialize(inner)),
            Value::Object(object) => {
                let mut class = PhpArray::new();
                class.insert("class", object.class().into());
                Value::Array(class)
            }
            other => other.clone(),
        };
        if !matches!(value, Value::Null) || *key == Key::from("extra") {
            out.insert(key.clone(), value);
        }
    }
    out
}

/// A random version 4 UUID, as rollbar/rollbar's `Utilities::uuid4()`.
fn uuid_v4() -> String {
    let mut bytes = [0_u8; 16];
    if getrandom::fill(&mut bytes).is_err() {
        return String::new();
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let mut hex = String::with_capacity(32);
    for byte in bytes {
        let _ = write!(hex, "{byte:02x}");
    }
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}
