//! FirePHPHandlerTest.php at monolog/monolog e371dd28. The test
//! subclass's `sendHeader()` and `isWebRequest()` are a
//! [`RecordingRequest`]; the static state belongs to a thread, so each
//! test resets that of its own.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/FirePHPHandlerTest.php

use std::sync::Arc;
use std::thread;

use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{
    FirePHPHandler, FormattableHandlerInterface, HandlerInterface,
};
use rstest::{fixture, rstest};

use super::web_support::RecordingRequest;
use crate::support::{IdentityFormatter, get_record};

/// `setUp()`: `resetStatic()` and a `FirePHP` user agent.
#[fixture]
fn request() -> Arc<RecordingRequest> {
    FirePHPHandler::reset_static();
    RecordingRequest::with_agent("Monolog Test; FirePHP/1.0")
}

fn handler(request: &Arc<RecordingRequest>) -> FirePHPHandler {
    let handler = FirePHPHandler::new(Level::Debug, true, request.shared()).unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler
}

fn headers(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, content)| ((*name).to_owned(), (*content).to_owned()))
        .collect()
}

const INIT: [(&str, &str); 3] = [
    (
        "X-Wf-Protocol-1",
        "http://meta.wildfirehq.org/Protocol/JsonStream/0.2",
    ),
    (
        "X-Wf-1-Structure-1",
        "http://meta.firephp.org/Wildfire/Structure/FirePHP/FirebugConsole/0.1",
    ),
    (
        "X-Wf-1-Plugin-1",
        "http://meta.firephp.org/Wildfire/Plugin/FirePHP/Library-FirePHPCore/0.3",
    ),
];

#[rstest]
fn testHeaders(request: Arc<RecordingRequest>) {
    let handler = handler(&request);
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Warning, "test")).unwrap();

    let mut expected = headers(&INIT);
    expected.extend(headers(&[
        ("X-Wf-1-1-1-1", "test"),
        ("X-Wf-1-1-1-2", "test"),
    ]));

    assert_eq!(expected, request.get_headers());
}

#[rstest]
fn testConcurrentHandlers(request: Arc<RecordingRequest>) {
    let request2 = RecordingRequest::with_agent("Monolog Test; FirePHP/1.0");
    let handler1 = handler(&request);
    handler1.handle(get_record(Level::Debug, "test")).unwrap();
    handler1.handle(get_record(Level::Warning, "test")).unwrap();

    let handler2 = handler(&request2);
    handler2.handle(get_record(Level::Debug, "test")).unwrap();
    handler2.handle(get_record(Level::Warning, "test")).unwrap();

    let mut expected = headers(&INIT);
    expected.extend(headers(&[
        ("X-Wf-1-1-1-1", "test"),
        ("X-Wf-1-1-1-2", "test"),
    ]));
    let expected2 = headers(&[("X-Wf-1-1-1-3", "test"), ("X-Wf-1-1-1-4", "test")]);

    assert_eq!(
        (expected, expected2),
        (request.get_headers(), request2.get_headers())
    );
}

/// Two requests at the same time (no upstream test): a PHP static lives for
/// one request, so each response has the protocol headers and starts its
/// messages at 1.
#[rstest]
fn another_request_starts_its_own_sequence(request: Arc<RecordingRequest>) {
    let send = |request: &Arc<RecordingRequest>| {
        handler(request)
            .handle(get_record(Level::Debug, "test"))
            .unwrap();
        request.get_headers()
    };
    let other =
        thread::spawn(move || send(&RecordingRequest::with_agent("Monolog Test; FirePHP/1.0")))
            .join()
            .unwrap();

    let mut expected = headers(&INIT);
    expected.extend(headers(&[("X-Wf-1-1-1-1", "test")]));
    assert_eq!((expected.clone(), expected), (send(&request), other));
}
