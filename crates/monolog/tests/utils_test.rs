//! UtilsTest.php at monolog/monolog d7059e4c (the tests that need no
//! reflection or wrapping formatters). Names and assertions are
//! PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/UtilsTest.php

use std::env;

use monolog::utils;
use php_value::json::JsonError;
use php_value::object::{GenericObject, StdClass};
use php_value::{PhpArray, Value};
use rstest::rstest;

/// `new class {}` in a file: PHP names the class after its parent (or
/// `class`), `@anonymous`, a NUL byte and its declaration site.
fn anonymous(parent: &str) -> Value {
    Value::new_object(GenericObject::new(
        format!("{parent}@anonymous\0/app/tests/UtilsTest.php:32$0"),
        PhpArray::new(),
    ))
}

#[rstest]
#[case::std_class("stdClass", StdClass::object(PhpArray::new()))]
#[case::anonymous("class@anonymous", anonymous("class"))]
#[case::anonymous_child("stdClass@anonymous", anonymous("stdClass"))]
fn testGetClass(#[case] expected: &str, #[case] object: Value) {
    let object = object.as_object().unwrap();
    assert_eq!(utils::get_class(object.as_ref()), expected);
}

fn cwd() -> String {
    env::current_dir().unwrap().to_string_lossy().into_owned()
}

#[rstest]
#[case::absolute("/foo/bar", "/foo/bar")]
#[case::file_relative("file://{cwd}/bla", "file://bla")]
#[case::relative("{cwd}/bla", "bla")]
#[case::dot_relative("{cwd}/./bla", "./bla")]
#[case::file_absolute("file:///foo/bar", "file:///foo/bar")]
#[case::other_scheme("any://foo", "any://foo")]
#[case::network("\\\\network\\path", "\\\\network\\path")]
fn testCanonicalizePath(#[case] expected: &str, #[case] input: &str) {
    assert_eq!(
        expected.replace("{cwd}", &cwd()),
        utils::canonicalize_path(input)
    );
}

#[rstest]
#[case::depth(Some(JsonError::Depth), "Maximum stack depth exceeded")]
#[case::state(Some(JsonError::StateMismatch), "Underflow or the modes mismatch")]
#[case::ctrl(Some(JsonError::CtrlChar), "Unexpected control character found")]
#[case::default(None, "Unknown error")]
fn testHandleJsonErrorFailure(#[case] code: Option<JsonError>, #[case] msg: &str) {
    let error = utils::handle_json_error(code, &"faked".into(), None).unwrap_err();
    assert!(error.class == "RuntimeException" && error.message.to_string_lossy().contains(msg));
}

#[rstest]
#[case::null(Value::Null, Value::Null)]
#[case::int(Value::Int(123), Value::Int(123))]
#[case::float(Value::Float(123.45), Value::Float(123.45))]
#[case::bool_false(Value::Bool(false), Value::Bool(false))]
#[case::bool_true(Value::Bool(true), Value::Bool(true))]
#[case::ascii_string("abcdef".into(), "abcdef".into())]
#[case::latin9_string(
    Value::String(b"\xB1\x31\xA4\xA6\xA8\xB4\xB8\xBC\xBD\xBE\xFF".as_slice().into()),
    "±1€ŠšŽžŒœŸÿ".into()
)]
#[case::unicode_string("¤¦¨´¸¼½¾€ŠšŽžŒœŸ".into(), "¤¦¨´¸¼½¾€ŠšŽžŒœŸ".into())]
#[case::empty_array(Value::Array(PhpArray::new()), Value::Array(PhpArray::new()))]
#[case::array(
    Value::Array(PhpArray::list(["abcdef".into()])),
    Value::Array(PhpArray::list(["abcdef".into()]))
)]
fn testDetectAndCleanUtf8(#[case] input: Value, #[case] expect: Value) {
    assert!(expect.identical(&utils::detect_and_clean_utf8(&input)));
}

#[rstest]
#[case::one(Some("1"), Some(1))]
#[case::two(Some("2"), Some(2))]
#[case::two_five(Some("2.5"), Some(2))]
#[case::two_nine(Some("2.9"), Some(2))]
#[case::one_b(Some("1B"), None)]
#[case::one_x(Some("1X"), None)]
#[case::one_k(Some("1K"), Some(1024))]
#[case::one_space_k(Some("1 K"), Some(1024))]
#[case::spaced_m(Some("   5 M  "), Some(5 * 1024 * 1024))]
#[case::one_g(Some("1G"), Some(1_073_741_824))]
#[case::empty(Some(""), None)]
#[case::null(None, None)]
#[case::a(Some("A"), None)]
#[case::aa(Some("AA"), None)]
#[case::b(Some("B"), None)]
#[case::bb(Some("BB"), None)]
#[case::g(Some("G"), None)]
#[case::gg(Some("GG"), None)]
#[case::minus_one(Some("-1"), Some(-1))]
#[case::minus_123(Some("-123"), Some(-123))]
#[case::minus_1a(Some("-1A"), Some(-1))]
#[case::minus_1b(Some("-1B"), Some(-1))]
#[case::minus_123g(Some("-123G"), Some(-123))]
#[case::minus_b(Some("-B"), None)]
#[case::minus_a(Some("-A"), None)]
#[case::minus(Some("-"), None)]
fn testExpandIniShorthandBytes(#[case] input: Option<&str>, #[case] expected: Option<i64>) {
    assert_eq!(expected, utils::expand_ini_shorthand_bytes(input));
}
