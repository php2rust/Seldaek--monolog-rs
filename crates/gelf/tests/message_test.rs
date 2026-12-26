//! MessageTest.php at graylog2/gelf-php 2.0.2.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/MessageTest.php

use std::ptr;

use php2rs_compatibility_tools::date;
use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};
use php2rs_graylog2_gelf_php::{Message, MessageInterface};
use rstest::{fixture, rstest};

use crate::support::array;

/// `setUp()`.
#[fixture]
fn message() -> Message {
    Message::new()
}

/// `microtime(true)`.
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP's microtime(true) is a float"
)]
fn microtime() -> f64 {
    let (seconds, microseconds) = date::system_now();
    seconds as f64 + f64::from(microseconds) / 1_000_000.0
}

#[rstest]
fn testTimestamp(mut message: Message) {
    let before = (
        message.get_timestamp() <= microtime(),
        message.get_timestamp() > 0.0,
    );
    message.set_timestamp(123_i64);
    assert_eq!(
        (true, true, 123.0),
        (before.0, before.1, message.get_timestamp())
    );
}

#[rstest]
fn testVersion(message: Message) {
    assert_eq!("1.1", message.get_version());
}

#[rstest]
fn testHost(mut message: Message) {
    // default is current hostname
    let default = message.get_host();
    message.set_host("example.local");
    assert_eq!(
        (
            gethostname::gethostname().to_string_lossy().into_owned(),
            "example.local".to_owned()
        ),
        (default, message.get_host())
    );
}

#[rstest]
fn testLevel(mut message: Message) {
    let default = (
        message.get_syslog_level().unwrap(),
        message.get_level().unwrap(),
    );
    message.set_level(0).unwrap();
    let numeric = (
        message.get_syslog_level().unwrap(),
        message.get_level().unwrap(),
    );
    message.set_level("emergency").unwrap();
    let named = (
        message.get_syslog_level().unwrap(),
        message.get_level().unwrap(),
    );
    assert_eq!(
        [(1, "alert"), (0, "emergency"), (0, "emergency")],
        [default, numeric, named]
    );
}

/// `setLevel()` with a level that is not one: the error.
fn level_invalid(mut message: Message, level: Value, expected: &str) {
    let error = message.set_level(level).unwrap_err();
    assert_eq!(
        ("RuntimeException", PhpString::from(expected)),
        (error.class.as_str(), error.message)
    );
}

#[rstest]
fn testLevelInvalidString(message: Message) {
    level_invalid(
        message,
        "invalid".into(),
        "Cannot convert log-level 'invalid' to syslog-style",
    );
}

#[rstest]
fn testLevelInvalidInteger(message: Message) {
    level_invalid(
        message,
        Value::Int(8),
        "Cannot convert log-level '8' to syslog-style",
    );
}

#[rstest]
#[case::lower(Value::from("alert"))]
#[case::upper(Value::from("ALERT"))]
#[case::integer(Value::Int(1))]
fn testLogLevelToPsr(#[case] level: Value) {
    assert_eq!(Ok("alert"), Message::log_level_to_psr(&level));
}

#[test]
fn testLogLevelToPsrInvalidString() {
    let error = Message::log_level_to_psr(&"invalid".into()).unwrap_err();
    assert_eq!(
        (
            "RuntimeException",
            PhpString::from("Cannot convert log-level 'invalid' to psr-style")
        ),
        (error.class.as_str(), error.message)
    );
}

#[test]
fn testLogLevelToPsrInvalidInt() {
    let error = Message::log_level_to_psr(&Value::Int(-1)).unwrap_err();
    assert_eq!(
        (
            "RuntimeException",
            PhpString::from("Cannot convert log-level '-1' to psr-style")
        ),
        (error.class.as_str(), error.message)
    );
}

#[rstest]
fn testOptionalMessageFields(mut message: Message) {
    let empty = (message.get_full_message(), message.get_short_message());
    message.set_full_message(Some("full message".into()));
    message.set_short_message(Some("short message".into()));
    assert_eq!(
        (
            (None, None),
            (
                Some(PhpString::from("full message")),
                Some(PhpString::from("short message"))
            )
        ),
        (
            empty,
            (message.get_full_message(), message.get_short_message())
        )
    );
}

#[rstest]
fn testAdditionals(mut message: Message) {
    let empty = (
        message.get_all_additionals().len(),
        message.has_additional("foo"),
    );
    message.set_additional("foo", "bar".into()).unwrap();
    let first = (
        message.get_additional("foo").unwrap(),
        message.has_additional("foo"),
        message.get_all_additionals().len(),
    );
    message.set_additional("foo", "buk".into()).unwrap();
    let second = (
        message.get_additional("foo").unwrap(),
        message.get_all_additionals().len(),
        message.get_all_additionals(),
    );
    assert_eq!(
        (
            (0, false),
            (Value::from("bar"), true, 1),
            (Value::from("buk"), 1, array([("foo", "buk".into())]))
        ),
        (empty, first, second)
    );
}

#[rstest]
fn testSetAdditionalEmptyKey(mut message: Message) {
    let error = message.set_additional("", "test".into()).unwrap_err();
    assert_eq!(
        (
            "RuntimeException",
            PhpString::from("Additional field key cannot be empty")
        ),
        (error.class.as_str(), error.message)
    );
}

#[rstest]
fn testGetAdditionalInvalidKey(message: Message) {
    let error = message.get_additional("invalid").unwrap_err();
    assert_eq!(
        (
            "RuntimeException",
            PhpString::from("Additional key 'invalid' is not defined")
        ),
        (error.class.as_str(), error.message)
    );
}

#[rstest]
fn testSetTimestamp(mut message: Message) {
    let dt = DateTimeImmutable::new("@1393661544.3012", None).unwrap();
    message.set_timestamp(&dt);
    assert_eq!(
        dt.format("U.u").parse::<f64>().unwrap(),
        message.get_timestamp()
    );
}

#[rstest]
fn testMethodChaining(mut message: Message) -> Result<(), Thrown> {
    let address = ptr::from_ref(&message);
    let chained = message
        .set_timestamp(&DateTimeImmutable::now())
        .set_additional("test", "value".into())?
        .set_host("test")
        .set_full_message(Some("testtest".into()))
        .set_short_message(Some("test".into()))
        .set_level("ERROR")?
        .set_version("1.1");
    assert!(ptr::eq(address, chained));
    Ok(())
}

#[rstest]
fn testToArrayWithArrayData(mut message: Message) {
    message
        .set_additional("foo", Value::Array(array([("foo", "bar".into())])))
        .unwrap();
    let data = message.to_array().unwrap();
    let get = |key: &str| data.get(&key.into()).cloned();
    // the empty full and short messages are not in the array
    assert_eq!(
        (
            Some(Value::from(message.get_version())),
            Some(Value::from(message.get_host())),
            Some(Value::from(message.get_timestamp())),
            None,
            None,
            Some(Value::from(message.get_syslog_level().unwrap())),
        ),
        (
            get("version"),
            get("host"),
            get("timestamp"),
            get("full_message"),
            get("short_message"),
            get("level"),
        )
    );
}

#[rstest]
fn testToArrayV11(mut message: Message) {
    message.set_version("1.1");
    message.set_short_message(Some("lorem ipsum".into()));
    message.set_additional("foo", "bar".into()).unwrap();
    message.set_additional("bool-true", true.into()).unwrap();
    message.set_additional("bool-false", false.into()).unwrap();
    message.set_additional("int-zero", 0.into()).unwrap();
    let data = message.to_array().unwrap();
    let get = |key: &str| data.get(&key.into()).cloned();
    assert_eq!(
        [
            Some(Value::from("1.1")),
            Some(Value::from("lorem ipsum")),
            Some(Value::from("bar")),
            Some(Value::Bool(true)),
            Some(Value::Bool(false)),
            Some(Value::Int(0)),
        ],
        [
            get("version"),
            get("short_message"),
            get("_foo"),
            get("_bool-true"),
            get("_bool-false"),
            get("_int-zero"),
        ]
    );
}
