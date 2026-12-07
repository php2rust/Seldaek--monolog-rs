//! ChromePHPHandlerTest.php at monolog/monolog d7059e4c. The test
//! subclass's `sendHeader()` and `isWebRequest()` are a
//! [`RecordingRequest`]; the static state is process-wide, so the tests
//! run one at a time.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/ChromePHPHandlerTest.php

#![expect(
    clippy::used_underscore_binding,
    reason = "the fixture's lock guard is held for the test, not read"
)]

use std::sync::{Arc, Mutex, MutexGuard};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use monolog::handler::{ChromePHPHandler, FormattableHandlerInterface, HandlerInterface};
use monolog::{Level, utils};
use php_value::{PhpArray, Value};
use rstest::{fixture, rstest};

use super::web_support::RecordingRequest;
use crate::support::{IdentityFormatter, get_record, record_with};

/// The `ChromePHP` tests, one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

/// `setUp()`: `resetStatic()`, under the lock.
#[fixture]
fn serial() -> MutexGuard<'static, ()> {
    let guard = SERIAL.lock().unwrap();
    ChromePHPHandler::reset_static();
    guard
}

fn handler(request: &Arc<RecordingRequest>, identity: bool) -> ChromePHPHandler {
    let handler = ChromePHPHandler::new(Level::Debug, true, request.shared()).unwrap();
    if identity {
        handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    }
    handler
}

fn list<const N: usize>(values: [&str; N]) -> Value {
    Value::Array(PhpArray::list(values.map(Value::from)))
}

/// `['X-ChromeLogger-Data' => base64_encode(json_encode([...]))]`.
fn expected(rows: Vec<Value>) -> Vec<(String, String)> {
    let mut json = PhpArray::new();
    json.insert("version", "4.0".into());
    json.insert("columns", list(["label", "log", "backtrace", "type"]));
    json.insert("rows", Value::Array(PhpArray::list(rows)));
    json.insert("request_uri", "".into());
    let encoded = utils::json_encode(&Value::Array(json), Some(0), false).unwrap();
    vec![("X-ChromeLogger-Data".to_owned(), STANDARD.encode(encoded))]
}

#[rstest]
#[case::chrome("Monolog Test; Chrome/1.0")]
#[case::firefox("Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:52.0) Gecko/20100101 Firefox/52.0")]
#[case::chromium(
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Ubuntu Chromium/56.0.2924.76 Chrome/56.0.2924.76 Safari/537.36"
)]
#[case::headless(
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome Safari/537.36"
)]
fn testHeaders(#[from(serial)] _serial: MutexGuard<'static, ()>, #[case] agent: &str) {
    let request = RecordingRequest::with_agent(agent);
    let handler = handler(&request, true);
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Warning, "test")).unwrap();

    assert_eq!(
        expected(vec!["test".into(), "test".into()]),
        request.get_headers()
    );
}

#[rstest]
fn testHeadersOverflow(#[from(serial)] _serial: MutexGuard<'static, ()>) {
    let request = RecordingRequest::with_agent("Monolog Test; Chrome/1.0");
    let handler = handler(&request, false);
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler
        .handle(record_with(Level::Warning, &"a".repeat(2 * 1024)))
        .unwrap();

    // overflow chrome headers limit
    handler
        .handle(record_with(Level::Warning, &"b".repeat(2 * 1024)))
        .unwrap();

    let a = "a".repeat(2 * 1024);
    assert_eq!(
        expected(vec![
            list(["test", "test", "unknown", "log"]),
            list(["test", &a, "unknown", "warn"]),
            list([
                "monolog",
                "Incomplete logs, chrome header size limit reached",
                "unknown",
                "warn",
            ]),
        ]),
        request.get_headers()
    );
}

#[rstest]
fn testConcurrentHandlers(#[from(serial)] _serial: MutexGuard<'static, ()>) {
    let request = RecordingRequest::with_agent("Monolog Test; Chrome/1.0");
    let handler1 = handler(&request, true);
    handler1.handle(get_record(Level::Debug, "test")).unwrap();
    handler1.handle(get_record(Level::Warning, "test")).unwrap();

    let request2 = RecordingRequest::with_agent("Monolog Test; Chrome/1.0");
    let handler2 = handler(&request2, true);
    handler2.handle(get_record(Level::Debug, "test")).unwrap();
    handler2.handle(get_record(Level::Warning, "test")).unwrap();

    assert_eq!(
        expected(vec![
            "test".into(),
            "test".into(),
            "test".into(),
            "test".into()
        ]),
        request2.get_headers()
    );
}
