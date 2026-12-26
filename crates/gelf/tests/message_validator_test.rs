//! MessageValidatorTest.php at graylog2/gelf-php 2.0.2. The mocked
//! message is a [`MockMessage`]; each data-provider version is a case.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/MessageValidatorTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_graylog2_gelf_php::{MessageValidator, MessageValidatorInterface};
use rstest::rstest;

use crate::support::{MockMessage, array};

/// `getMessage($shortMessage, $host, $version, $additionals)`.
fn get_message(
    short_message: Option<&str>,
    host: &str,
    version: &str,
    additionals: PhpArray,
) -> MockMessage {
    MockMessage {
        version: version.to_owned(),
        host: host.to_owned(),
        short_message: short_message.map(Into::into),
        additionals,
        to_array: PhpArray::new(),
    }
}

/// `validate($message, $reason)`: the answer and the reason.
fn validate(message: &MockMessage) -> (bool, String) {
    let mut reason = String::new();
    let valid = MessageValidator.validate(message, &mut reason).unwrap();
    (valid, reason)
}

#[rstest]
#[case::v1_0("1.0")]
#[case::v1_1("1.1")]
fn testValid(#[case] version: &str) {
    let msg = get_message(Some("lorem"), "example.local", version, PhpArray::new());
    assert!(validate(&msg).0);
}

#[rstest]
#[case::v1_0("1.0")]
#[case::v1_1("1.1")]
fn testMissingShortMessage(#[case] version: &str) {
    let msg = get_message(None, "example.local", version, PhpArray::new());
    let (valid, reason) = validate(&msg);
    assert_eq!((false, true), (valid, reason.contains("short-message")));
}

#[rstest]
#[case::v1_0("1.0")]
#[case::v1_1("1.1")]
fn testInvalidAddtionalFieldID(#[case] version: &str) {
    let msg = get_message(
        Some("lorem ipsum"),
        "example.local",
        version,
        array([("id", Value::Int(1))]),
    );
    let (valid, reason) = validate(&msg);
    assert_eq!((false, true), (valid, reason.contains("id")));
}

#[test]
fn testInvalidAddtionalKeyV11() {
    let msg = get_message(
        Some("lorem"),
        "example.local",
        "1.1",
        array([("foo?", Value::Int(1))]),
    );
    let (valid, reason) = validate(&msg);
    assert_eq!((false, true), (valid, reason.contains("additional")));
}
