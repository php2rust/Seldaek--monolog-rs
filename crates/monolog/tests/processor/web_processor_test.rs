//! WebProcessorTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/WebProcessorTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::processor::{ProcessorInterface, ServerData, WebProcessor};

use crate::support::{array, record};

/// `$processor($this->getRecord())->extra`.
fn extra(processor: &WebProcessor) -> PhpArray {
    processor.process(record()).unwrap().extra
}

/// `$extra[$key]`.
fn get(extra: &PhpArray, key: &str) -> Value {
    extra.get(&key.into()).cloned().unwrap_or_default()
}

/// The server variables of most tests.
fn server() -> PhpArray {
    array([
        ("REQUEST_URI", "A".into()),
        ("REMOTE_ADDR", "B".into()),
        ("REQUEST_METHOD", "C".into()),
        ("SERVER_NAME", "F".into()),
    ])
}

#[test]
fn testProcessor() {
    let server = array([
        ("REQUEST_URI", "A".into()),
        ("REMOTE_ADDR", "B".into()),
        ("REQUEST_METHOD", "C".into()),
        ("HTTP_REFERER", "D".into()),
        ("SERVER_NAME", "F".into()),
        ("UNIQUE_ID", "G".into()),
    ]);
    let processor = WebProcessor::new(ServerData::Array(server.clone()), None);
    let extra = extra(&processor);
    let pairs = [
        ("REQUEST_URI", "url"),
        ("REMOTE_ADDR", "ip"),
        ("REQUEST_METHOD", "http_method"),
        ("HTTP_REFERER", "referrer"),
        ("SERVER_NAME", "server"),
        ("UNIQUE_ID", "unique_id"),
    ];
    let actual: Vec<_> = pairs
        .iter()
        .map(|(_, field)| get(&extra, field).to_php_string())
        .collect();
    let expected: Vec<_> = pairs
        .iter()
        .map(|(name, _)| get(&server, name).to_php_string())
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn testProcessorDoNothingIfNoRequestUri() {
    let server = array([("REMOTE_ADDR", "B".into()), ("REQUEST_METHOD", "C".into())]);
    let processor = WebProcessor::new(ServerData::Array(server), None);
    assert!(extra(&processor).is_empty());
}

#[test]
fn testProcessorReturnNullIfNoHttpReferer() {
    let processor = WebProcessor::new(ServerData::Array(server()), None);
    assert!(get(&extra(&processor), "referrer").is_null());
}

#[test]
fn testProcessorDoesNotAddUniqueIdIfNotPresent() {
    let processor = WebProcessor::new(ServerData::Array(server()), None);
    assert!(!extra(&processor).contains_key(&"unique_id".into()));
}

#[test]
fn testProcessorAddsOnlyRequestedExtraFields() {
    let fields = PhpArray::list(["url".into(), "http_method".into()]);
    let processor = WebProcessor::new(ServerData::Array(server()), Some(fields));
    let expected = array([("url", "A".into()), ("http_method", "C".into())]);
    assert!(Value::Array(extra(&processor)).identical(&Value::Array(expected)));
}

#[test]
fn testProcessorAddsOnlyRequestedExtraFieldsIncludingOptionalFields() {
    let server = array([("REQUEST_URI", "A".into()), ("UNIQUE_ID", "X".into())]);
    let processor = WebProcessor::new(
        ServerData::Array(server),
        Some(PhpArray::list(["url".into()])),
    );
    let expected = array([("url", "A".into())]);
    assert!(Value::Array(extra(&processor)).identical(&Value::Array(expected)));
}

#[test]
fn testProcessorConfiguringOfExtraFields() {
    let fields = array([("url", "REMOTE_ADDR".into())]);
    let processor = WebProcessor::new(ServerData::Array(server()), Some(fields));
    let expected = array([("url", "B".into())]);
    assert!(Value::Array(extra(&processor)).identical(&Value::Array(expected)));
}
