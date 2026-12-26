//! ChromePHPHandlerTest.php at monolog/monolog e371dd28. The test
//! subclass's `sendHeader()` and `isWebRequest()` are a
//! [`RecordingRequest`]; the static state belongs to a thread, so each
//! test resets that of its own.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/ChromePHPHandlerTest.php

use std::sync::Arc;
use std::thread;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::handler::{
    ChromePHPHandler, FormattableHandlerInterface, HandlerInterface,
};
use php2rs_seldaek_monolog::{Level, utils};
use rstest::{fixture, rstest};

use super::web_support::RecordingRequest;
use crate::support::{IdentityFormatter, get_record, record_with};

/// `setUp()`: `resetStatic()`, and a request from Chrome.
#[fixture]
fn request() -> Arc<RecordingRequest> {
    ChromePHPHandler::reset_static();
    RecordingRequest::with_agent("Monolog Test; Chrome/1.0")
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
fn testHeaders(#[case] agent: &str) {
    ChromePHPHandler::reset_static();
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
fn testHeadersOverflow(request: Arc<RecordingRequest>) {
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
fn testConcurrentHandlers(request: Arc<RecordingRequest>) {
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

/// Two requests at the same time (no upstream test): a PHP static lives for
/// one request, so a visitor without the extension does not turn the header
/// off for another one, and gets none of the other one's rows.
#[rstest]
fn another_request_has_rows_and_flags_of_its_own(request: Arc<RecordingRequest>) {
    let other = thread::spawn(|| {
        let request = RecordingRequest::with_agent("curl/8.0");
        handler(&request, true)
            .handle(get_record(Level::Debug, "theirs"))
            .unwrap();
        request.get_headers()
    })
    .join()
    .unwrap();
    handler(&request, true)
        .handle(record_with(Level::Debug, "mine"))
        .unwrap();

    assert_eq!(
        (expected(vec!["mine".into()]), Vec::new()),
        (request.get_headers(), other)
    );
}

#[rstest]
fn testHandleBatchSkipsRecordsBelowHandlerLevel(request: Arc<RecordingRequest>) {
    let handler = ChromePHPHandler::new(Level::Warning, true, request.shared()).unwrap();
    handler
        .handle_batch(vec![
            get_record(Level::Debug, "test"),
            get_record(Level::Warning, "test"),
        ])
        .unwrap();

    assert_eq!(
        expected(vec![list(["test", "test", "unknown", "warn"])]),
        request.get_headers()
    );
}
