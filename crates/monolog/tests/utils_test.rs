//! UtilsTest.php at monolog/monolog e371dd28. Names and assertions are
//! PHPUnit's; the classes with `#[\SensitiveParameter]` parameters
//! declare them with `utils::declare_sensitive_parameters`.
//!
//! Upstream: monolog/monolog tests/Monolog/UtilsTest.php

use std::env;
use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::json::JsonError;
use php2rs_compatibility_tools::value::object::{GenericObject, StdClass};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rs_seldaek_monolog::formatter::{
    FormatterInterface, LineFormatter, RedactingFormatter, RedactingOptions,
};
use php2rs_seldaek_monolog::{LogRecord, SharedFormatter, shared, utils};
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

#[test]
fn testUnwrapFormatterReturnsPlainFormattersAsIs() {
    let formatter: SharedFormatter = shared(LineFormatter::default());
    assert!(Arc::ptr_eq(
        &formatter,
        &utils::unwrap_formatter(&formatter)
    ));
}

fn redacting(formatter: SharedFormatter) -> SharedFormatter {
    shared(RedactingFormatter::new(formatter, RedactingOptions::default()).unwrap())
}

#[test]
fn testUnwrapFormatterResolvesNestedWrappers() {
    let inner: SharedFormatter = shared(LineFormatter::default());
    let wrapped = redacting(redacting(SharedFormatter::clone(&inner)));
    assert!(Arc::ptr_eq(&inner, &utils::unwrap_formatter(&wrapped)));
}

/// A `WrappingFormatterInterface` that wraps itself.
struct SelfWrappingFormatter(Weak<Self>);

impl FormatterInterface for SelfWrappingFormatter {
    fn format(&self, _record: &LogRecord) -> Result<Value, Thrown> {
        Ok("".into())
    }

    fn format_batch(&self, _records: &[LogRecord]) -> Result<Value, Thrown> {
        Ok("".into())
    }

    fn get_wrapped_formatter(&self) -> Option<SharedFormatter> {
        self.0.upgrade().map(|this| this as SharedFormatter)
    }
}

#[test]
fn testUnwrapFormatterTerminatesOnASelfWrappingFormatter() {
    let formatter: SharedFormatter = Arc::new_cyclic(|this| SelfWrappingFormatter(this.clone()));
    assert!(Arc::ptr_eq(
        &formatter,
        &utils::unwrap_formatter(&formatter)
    ));
}

/// `ReflectionProperty::getValue()` for the classes below: their
/// properties are not read here.
fn no_reader(_object: &dyn PhpObject, _name: &str) -> Option<Value> {
    None
}

/// The test classes of `provideClassesWithSensitiveParameters()`.
fn declare_test_classes() {
    utils::declare_sensitive_parameters(
        "Monolog\\SensitiveParams",
        &["pub", "prot", "priv"],
        no_reader,
    );
    utils::declare_sensitive_parameters(
        "Monolog\\SensitiveNonPromotedParam",
        &["notPromoted"],
        no_reader,
    );
    utils::declare_sensitive_parameters("Monolog\\UnmarkedParams", &[], no_reader);
    // the inherited constructor
    utils::declare_sensitive_parameters(
        "Monolog\\ExtendsSensitiveParams",
        &["pub", "prot", "priv"],
        no_reader,
    );
}

#[rstest]
#[case::promoted_any_visibility(&["pub", "prot", "priv"], "Monolog\\SensitiveParams")]
#[case::non_promoted(&["notPromoted"], "Monolog\\SensitiveNonPromotedParam")]
#[case::unmarked_parameters_only(&[], "Monolog\\UnmarkedParams")]
#[case::no_constructor(&[], "stdClass")]
#[case::inherited_constructor(&["pub", "prot", "priv"], "Monolog\\ExtendsSensitiveParams")]
#[case::unknown_class(&[], "Monolog\\ThisClassDoesNotExist")]
fn testGetSensitiveParameterNames(#[case] expected: &[&str], #[case] class: &str) {
    declare_test_classes();
    // twice, to make sure the cache returns the same thing
    let expected: Vec<String> = expected.iter().map(|&name| name.to_owned()).collect();
    assert_eq!(
        (expected.clone(), expected),
        (
            utils::get_sensitive_parameter_names(class),
            utils::get_sensitive_parameter_names(class),
        )
    );
}
