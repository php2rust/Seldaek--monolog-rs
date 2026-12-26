//! `RollbarApiLogger` against the item payloads that rollbar/rollbar
//! 4.2.1 sends (`tests/data/rollbar_payload.json`, recorded by
//! `oracle/recorders/rollbar_payload.php`). Not an upstream test.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, json};
use php2rs_seldaek_monolog::handler::curl::CurlRequest;
use php2rs_seldaek_monolog::handler::{RollbarApiLogger, RollbarConfig, RollbarLogger};
use php2rs_seldaek_monolog::throwable::{Frame, ThrowableObject};
use rstest::{fixture, rstest};

use super::curl_support::RecordingClient;
use crate::support::array;

const FILE: &str = "/r/rollbar_payload.php";

/// The recorded payload of `name`, without frame arguments (not kept
/// here) and with this logger's `language`.
fn recorded(name: &str) -> Value {
    let data = include_str!("../data/rollbar_payload.json");
    let Ok(Value::Array(cases)) = json::decode_assoc(data.as_bytes(), 512, false) else {
        return Value::Null;
    };
    let mut payload = cases.get(&Key::from(name)).cloned().unwrap_or_default();
    strip_args(&mut payload);
    if let Value::Array(payload) = &mut payload
        && let Some(Value::Array(data)) = payload.get_mut(&Key::from("data"))
    {
        data.insert("language", "rust".into());
    }
    payload
}

/// Removes the `args` entries of the frames.
fn strip_args(value: &mut Value) {
    if let Value::Array(array) = value {
        array.remove(&Key::from("args"));
        let keys: Vec<Key> = array.keys().cloned().collect();
        for key in keys {
            if let Some(inner) = array.get_mut(&key) {
                strip_args(inner);
            }
        }
    }
}

#[fixture]
fn client() -> Arc<RecordingClient> {
    Arc::new(RecordingClient::answering("{\"err\":0}"))
}

/// The recorder's logger: access token and environment `test`.
fn config() -> RollbarConfig {
    RollbarConfig {
        environment: "test".to_owned(),
        ..RollbarConfig::new("ad865e76e7fb496fab096ac07b1dbabb")
    }
}

fn logger(client: &Arc<RecordingClient>, config: RollbarConfig) -> RollbarApiLogger {
    RollbarApiLogger::new(config, client.clone())
}

/// `thrower($previous)`: the exception at the recorder's lines.
fn thrower(call_line: i64, previous: Option<ThrowableObject>) -> Value {
    let exception = ThrowableObject::new(Thrown::new("RuntimeException", "boom", 3))
        .at(FILE, 53)
        .with_trace(vec![Frame {
            file: Some(FILE.to_owned()),
            line: Some(call_line),
            function: "thrower".to_owned(),
            class: None,
            call_type: None,
        }]);
    match previous {
        Some(previous) => exception.with_previous(previous),
        None => exception,
    }
    .object()
}

fn message_context() -> PhpArray {
    let mut list = PhpArray::new();
    list.insert(0, Value::Bool(true));
    list.insert(1, Value::Null);
    list.insert(2, Value::Float(1.5));
    array([
        ("foo", "bar".into()),
        (
            "nested",
            Value::Array(array([("a", Value::Int(1)), ("b", Value::Array(list))])),
        ),
        ("level", "warning".into()),
        ("monolog_level", "WARNING".into()),
        ("channel", "test".into()),
        ("datetime", "1700000000".into()),
    ])
}

#[rstest]
#[case::message("message", "warning", "A message".into(), message_context())]
#[case::empty_context("empty_context", "info", "Hello".into(), PhpArray::new())]
#[case::exception(
    "exception",
    "error",
    thrower(74, None),
    array([("level", "error".into()), ("channel", "app".into())])
)]
#[case::exception_with_previous(
    "exception_with_previous",
    "critical",
    thrower(
        79,
        Some(ThrowableObject::new(Thrown::new("LogicException", "first", 0)).at(FILE, 79))
    ),
    array([("level", "critical".into())])
)]
fn payload_matches_rollbar_php(
    #[case] name: &str,
    #[case] level: &str,
    #[case] to_log: Value,
    #[case] context: PhpArray,
    client: Arc<RecordingClient>,
) {
    let payload = logger(&client, config())
        .payload(level, &to_log, &context)
        .unwrap();
    assert_eq!(Value::Array(payload), recorded(name));
}

/// A message with an exception in the context: the message is the
/// exception message, the exception's own message its description.
#[rstest]
fn context_exception_takes_the_message(client: Arc<RecordingClient>) {
    let context = array([("exception", thrower(74, None))]);
    let payload = logger(&client, config())
        .payload("error", &"Failed".into(), &context)
        .unwrap();
    let exception = ["data", "body", "trace", "exception"]
        .iter()
        .try_fold(&Value::Array(payload), |value, key| match value {
            Value::Array(array) => array.get(&Key::from(*key)),
            _ => None,
        })
        .cloned();
    assert_eq!(
        exception,
        Some(Value::Array(array([
            ("class", "RuntimeException".into()),
            ("message", "Failed".into()),
            ("description", "boom".into()),
        ])))
    );
}

/// What one request carries: URL, headers, and the item's level and
/// access token.
fn summary(request: &CurlRequest) -> (String, Vec<String>, Option<Value>, Option<Value>) {
    let decoded = json::decode_assoc(&request.post_fields, 512, false).unwrap_or_default();
    let Value::Array(item) = decoded else {
        return (request.url.clone(), request.headers.clone(), None, None);
    };
    let level = match item.get(&Key::from("data")) {
        Some(Value::Array(data)) => data.get(&Key::from("level")).cloned(),
        _ => None,
    };
    (
        request.url.clone(),
        request.headers.clone(),
        level,
        item.get(&Key::from("access_token")).cloned(),
    )
}

#[rstest]
fn log_sends_one_item(client: Arc<RecordingClient>) {
    logger(&client, config())
        .log("warning", &"A message".into(), &PhpArray::new())
        .unwrap();
    let requests: Vec<_> = client
        .requests
        .lock()
        .unwrap()
        .iter()
        .map(summary)
        .collect();
    assert_eq!(
        requests,
        vec![(
            "https://api.rollbar.com/api/1/item/".to_owned(),
            vec!["X-Rollbar-Access-Token: ad865e76e7fb496fab096ac07b1dbabb".to_owned()],
            Some("warning".into()),
            Some("ad865e76e7fb496fab096ac07b1dbabb".into()),
        )]
    );
}

/// In batched mode, items wait for `flush()` or a full batch.
#[rstest]
#[case::before_flush(false, 0)]
#[case::after_flush(true, 3)]
fn batched_items_wait(#[case] flush: bool, #[case] sent: usize, client: Arc<RecordingClient>) {
    let logger = logger(
        &client,
        RollbarConfig {
            batched: true,
            ..config()
        },
    );
    for level in ["info", "warning", "error"] {
        logger.log(level, &"x".into(), &PhpArray::new()).unwrap();
    }
    if flush {
        logger.flush().unwrap();
    }
    assert_eq!(client.requests.lock().unwrap().len(), sent);
}

/// A full batch is sent before the next item is queued.
#[rstest]
fn full_batch_is_sent(client: Arc<RecordingClient>) {
    let logger = logger(
        &client,
        RollbarConfig {
            batched: true,
            batch_size: 2,
            ..config()
        },
    );
    for level in ["info", "warning", "error"] {
        logger.log(level, &"x".into(), &PhpArray::new()).unwrap();
    }
    assert_eq!(client.requests.lock().unwrap().len(), 2);
}
