//! RedactingFormatterTest.php at monolog/monolog e371dd28.
//!
//! The test classes with `#[\SensitiveParameter]` constructor parameters
//! declare them with `utils::declare_sensitive_parameters`, and read
//! their private properties as PHP's reflection does.
//!
//! Not ported: the cyclic object graphs (`SensitiveCyclicHolder`, the
//! `cyclic graph` data set and `testCyclicGraphSecretsAreStillFound`) and
//! the self-referencing arrays: a `php2rs_compatibility_tools::value::Value` cannot hold a
//! reference cycle, and its JSON encoder relies on that. Also
//! `testARecordIsDroppedRatherThanLeakedWhenAPatternCannotBeApplied`: a
//! record message is a Rust `String` and cannot hold the invalid UTF-8
//! byte that makes the `/u` pattern fail.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/RedactingFormatterTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::json::{JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE};
use php2rs_compatibility_tools::value::object::{
    EnumCase, GenericObject, StdClass, StringableObject,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value, ops};
use php2rs_seldaek_monolog::formatter::{
    FormatterInterface, HtmlFormatter, JsonFormatter, LineFormatter, NormalizerFormatter,
    RedactingFormatter, RedactingOptions,
};
use php2rs_seldaek_monolog::processor::{ProcessorInterface, PsrLogMessageProcessor};
use php2rs_seldaek_monolog::throwable::ThrowableObject;
use php2rs_seldaek_monolog::utils::{self, SensitiveParameterValue};
use php2rs_seldaek_monolog::{LogRecord, SharedFormatter, shared};
use rstest::rstest;

use crate::support::{Record, array, get};

const NS: &str = "Monolog\\Formatter\\";

/// A test class with private properties and an optional `__toString()`.
#[derive(Debug)]
struct PrivateObject {
    class: String,
    public: PhpArray,
    private: PhpArray,
    to_string: Option<fn(&PhpArray) -> PhpString>,
}

impl PhpObject for PrivateObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        self.public.clone()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        self.to_string.map(|to_string| to_string(&self.private))
    }
}

/// `ReflectionProperty::getValue()` on a [`PrivateObject`] or a public
/// property.
fn read_property(object: &dyn PhpObject, name: &str) -> Option<Value> {
    let any: &dyn Any = object;
    if let Some(object) = any.downcast_ref::<PrivateObject>()
        && let Some(value) = object.private.get(&name.into())
    {
        return Some(value.clone());
    }
    object.properties().get(&name.into()).cloned()
}

/// Declares the `#[\SensitiveParameter]` parameters of the test classes.
fn declare() {
    for (class, names) in [
        ("SensitiveParamHolder", &["mySecretUrl"][..]),
        ("SensitiveDsnHolder", &["dsn"]),
        ("SensitiveNonPromotedHolder", &["token"]),
        ("ParentCredentials", &["token"]),
        // the inherited constructor
        ("ChildCredentials", &["token"]),
        ("StringableSecretHolder", &["token"]),
    ] {
        utils::declare_sensitive_parameters(&format!("{NS}{class}"), names, read_property);
    }
    utils::declare_sensitive_parameters(
        "class@anonymous\0/tests/Monolog/Formatter/RedactingFormatterTest.php:378$0",
        &["secret"],
        read_property,
    );
}

/// `new SensitiveParamHolder()`.
fn sensitive_param_holder() -> Value {
    Value::new_object(GenericObject::new(
        format!("{NS}SensitiveParamHolder"),
        array([
            ("id", "user-1".into()),
            ("mySecretUrl", "https://example.org/s3cret-webhook".into()),
        ]),
    ))
}

/// `new SensitiveDsnHolder()`.
fn sensitive_dsn_holder() -> Value {
    Value::new_object(PrivateObject {
        class: format!("{NS}SensitiveDsnHolder"),
        public: PhpArray::new(),
        private: array([("dsn", "mysql://user:hunter2@localhost/db".into())]),
        to_string: Some(|private| {
            let mut text = b"Connection(".to_vec();
            text.extend_from_slice(ops::to_string(&get(private, "dsn")).unwrap().as_bytes());
            text.push(b')');
            text.into()
        }),
    })
}

/// `new SensitiveNonPromotedHolder()`, or one made without its
/// constructor (`$token` not initialized).
fn sensitive_non_promoted_holder(initialized: bool) -> Value {
    let public = if initialized {
        array([("token", "tok-abcdefghij".into())])
    } else {
        PhpArray::new()
    };
    Value::new_object(GenericObject::new(
        format!("{NS}SensitiveNonPromotedHolder"),
        public,
    ))
}

/// `new SensitiveNestingHolder()`.
fn sensitive_nesting_holder() -> Value {
    Value::new_object(GenericObject::new(
        format!("{NS}SensitiveNestingHolder"),
        array([("inner", sensitive_param_holder())]),
    ))
}

/// `new ParentCredentials()` or `new ChildCredentials()`.
fn credentials(class: &str) -> Value {
    Value::new_object(PrivateObject {
        class: format!("{NS}{class}"),
        public: PhpArray::new(),
        private: array([("token", "tok-inherited-secret".into())]),
        to_string: Some(|private| {
            let mut text = b"token=".to_vec();
            text.extend_from_slice(ops::to_string(&get(private, "token")).unwrap().as_bytes());
            text.into()
        }),
    })
}

/// `new StringableSecret()`.
fn stringable_secret() -> Value {
    StringableObject::object(format!("{NS}StringableSecret"), "stringable-secret-value")
}

/// `new StringableSecretHolder()`.
fn stringable_secret_holder() -> Value {
    Value::new_object(PrivateObject {
        class: format!("{NS}StringableSecretHolder"),
        public: PhpArray::new(),
        private: array([("token", stringable_secret())]),
        to_string: Some(|private| {
            let mut text = b"auth=".to_vec();
            text.extend_from_slice(ops::to_string(&get(private, "token")).unwrap().as_bytes());
            text.into()
        }),
    })
}

/// `ThrowingStringable`: its `__toString()` throws.
#[derive(Debug)]
struct ThrowingStringable;

impl PhpObject for ThrowingStringable {
    fn class(&self) -> &'static str {
        "Monolog\\Formatter\\ThrowingStringable"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "__toString").then(|| Err(Thrown::new("RuntimeException", "nope", 0)))
    }
}

/// `capturingFormatter($captured)`: keeps the (already redacted) record
/// it gets.
#[derive(Default)]
struct CapturingFormatter {
    captured: Mutex<Option<LogRecord>>,
}

impl CapturingFormatter {
    fn captured(&self) -> LogRecord {
        self.captured.lock().unwrap().clone().unwrap()
    }
}

impl FormatterInterface for CapturingFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        *self.captured.lock().unwrap() = Some(record.clone());
        Ok("".into())
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        for record in records {
            *self.captured.lock().unwrap() = Some(record.clone());
        }
        Ok("".into())
    }
}

fn redacting(
    formatter: impl FormatterInterface + 'static,
    options: RedactingOptions,
) -> RedactingFormatter {
    declare();
    let formatter: SharedFormatter = shared(formatter);
    RedactingFormatter::new(formatter, options).unwrap()
}

fn line(format: &str) -> LineFormatter {
    LineFormatter::new(Some(format), Some("Y-m-d"))
}

fn no_keys(patterns: &[&str]) -> RedactingOptions {
    RedactingOptions {
        sensitive_keys: Vec::new(),
        patterns: patterns.iter().map(|&p| p.to_owned()).collect(),
        ..RedactingOptions::default()
    }
}

const BEARER: &str = r"{Bearer\s+[A-Za-z0-9._-]+}";

fn log(message: &'static str, context: PhpArray) -> LogRecord {
    Record {
        message,
        context,
        ..Record::default()
    }
    .build()
}

fn text(value: Value) -> String {
    match value {
        Value::String(string) => string.to_string_lossy().into_owned(),
        other => panic!("not a string: {other:?}"),
    }
}

fn format(formatter: &RedactingFormatter, record: &LogRecord) -> String {
    text(formatter.format(record).unwrap())
}

fn section(array: &PhpArray, key: &str, field: &str) -> Value {
    match get(array, key) {
        Value::Array(values) => get(&values, field),
        _ => Value::Null,
    }
}

fn redacted() -> Value {
    "[REDACTED]".into()
}

fn capture(options: RedactingOptions, record: &LogRecord) -> LogRecord {
    declare();
    let capturing = shared(CapturingFormatter::default());
    let formatter: SharedFormatter = capturing.clone();
    RedactingFormatter::new(formatter, options)
        .unwrap()
        .format(record)
        .unwrap();
    capturing.captured()
}

#[test]
fn testRedactsSensitiveKeysInContextAndExtra() {
    let record = Record {
        context: array([
            ("user", "rishi".into()),
            ("password", "super-secret".into()),
            (
                "nested",
                Value::Array(array([("api_key", "abc123".into())])),
            ),
        ]),
        extra: array([("token", "t-456".into()), ("irrelevant", "keep".into())]),
        ..Record::default()
    }
    .build();
    let captured = capture(RedactingOptions::default(), &record);
    assert_eq!(
        (
            Value::from("rishi"),
            redacted(),
            redacted(),
            redacted(),
            Value::from("keep"),
        ),
        (
            get(&captured.context, "user"),
            get(&captured.context, "password"),
            section(&captured.context, "nested", "api_key"),
            get(&captured.extra, "token"),
            get(&captured.extra, "irrelevant"),
        )
    );
}

#[test]
fn testKeyMatchingIsCaseInsensitive() {
    let record = log(
        "test",
        array([
            ("Password", "x".into()),
            ("AUTHORIZATION", "Bearer y".into()),
        ]),
    );
    let captured = capture(RedactingOptions::default(), &record);
    assert_eq!(
        (redacted(), redacted()),
        (
            get(&captured.context, "Password"),
            get(&captured.context, "AUTHORIZATION"),
        )
    );
}

#[test]
fn testRedactsPatternsInFinalOutput() {
    let formatter = redacting(line("%message% %context%"), no_keys(&[BEARER]));
    let output = format(
        &formatter,
        &log(
            "Auth header Bearer abc.def-ghi",
            array([("header", "Bearer zzz999".into())]),
        ),
    );
    assert_eq!(
        (true, false),
        (
            output.contains("Auth header [REDACTED]"),
            output.contains("Bearer")
        )
    );
}

#[test]
fn testTokenPatternConstantRedactsLongTokens() {
    let formatter = redacting(
        line("%message%"),
        no_keys(&[RedactingFormatter::TOKEN_PATTERN]),
    );
    let output = format(
        &formatter,
        &log(
            "token is test_0123456789abcdefghijklmnopqrstuvwxyz here",
            PhpArray::new(),
        ),
    );
    assert!(output.contains("token is [REDACTED] here"), "{output}");
}

#[test]
fn testSweepsSecretsHiddenInsideNormalizedObjects() {
    // The secret lives inside an exception that only becomes a string once
    // the wrapped JsonFormatter normalizes the record. Redacting the record
    // alone would miss it; running the patterns over the output catches it.
    let formatter = redacting(JsonFormatter::default(), no_keys(&[BEARER]));
    let exception = ThrowableObject::new(Thrown::new(
        "RuntimeException",
        "failed using Bearer abc.def-ghi",
        0,
    ));
    let output = format(
        &formatter,
        &log("test", array([("exception", exception.object())])),
    );
    assert_eq!(
        (false, true),
        (
            output.contains("Bearer abc.def-ghi"),
            output.contains("[REDACTED]")
        )
    );
}

#[test]
fn testSweepsArrayReturningFormatters() {
    let formatter = redacting(NormalizerFormatter::new(Some("Y-m-d")), no_keys(&[BEARER]));
    let Value::Array(output) = formatter
        .format(&log("Bearer abc.def-ghi", PhpArray::new()))
        .unwrap()
    else {
        panic!("not an array");
    };
    assert_eq!(redacted(), get(&output, "message"));
}

#[test]
fn testFormatBatchRedactsEachRecord() {
    let formatter = redacting(
        line("%message% %context%"),
        RedactingOptions {
            patterns: vec![BEARER.to_owned()],
            ..RedactingOptions::default()
        },
    );

    // LineFormatter::formatBatch joins records into a single string
    let output = text(
        formatter
            .format_batch(&[
                log("one Bearer aaa.bbb-ccc", array([("password", "p1".into())])),
                log("two", array([("token", "t2".into())])),
            ])
            .unwrap(),
    );
    assert_eq!(
        // password key, token key, and Bearer pattern
        (false, false, false, 3),
        (
            output.contains("Bearer"),
            output.contains("p1"),
            output.contains("t2"),
            output.matches("[REDACTED]").count(),
        )
    );
}

#[test]
fn testFormatBatchWithArrayReturningFormatter() {
    let formatter = redacting(
        NormalizerFormatter::new(Some("Y-m-d")),
        RedactingOptions::default(),
    );
    let Value::Array(output) = formatter
        .format_batch(&[
            log("test", array([("password", "p1".into())])),
            log("test", array([("token", "t2".into())])),
        ])
        .unwrap()
    else {
        panic!("not an array");
    };
    let context = |index: i64, key: &str| match output.get(&index.into()) {
        Some(Value::Array(record)) => section(record, "context", key),
        _ => Value::Null,
    };
    assert_eq!(
        (redacted(), redacted()),
        (context(0, "password"), context(1, "token"))
    );
}

#[test]
fn testThrowsOnInvalidPattern() {
    let formatter: SharedFormatter = shared(LineFormatter::default());
    let Err(thrown) = RedactingFormatter::new(
        formatter,
        RedactingOptions {
            patterns: vec!["{invalid".to_owned()],
            ..RedactingOptions::default()
        },
    ) else {
        panic!("no exception");
    };
    assert_eq!("InvalidArgumentException", thrown.class);
}

#[test]
fn testNoPatternsLeavesOutputUntouched() {
    let inner = line("%message%");
    let record = log(
        "a long token test_0123456789abcdefghijklmnopqrstuvwxyz",
        PhpArray::new(),
    );
    let expected = inner.format(&record).unwrap();
    let formatter = redacting(inner, no_keys(&[]));
    assert_eq!(expected, formatter.format(&record).unwrap());
}

#[test]
fn testCustomMask() {
    let captured = capture(
        RedactingOptions {
            mask: "***".to_owned(),
            ..RedactingOptions::default()
        },
        &log("test", array([("password", "x".into())])),
    );
    assert_eq!(Value::from("***"), get(&captured.context, "password"));
}

#[test]
fn testRedactsSensitiveParameterValues() {
    let formatter = redacting(line("%message% %context%"), RedactingOptions::default());
    let output = format(
        &formatter,
        &log("test", array([("user", sensitive_param_holder())])),
    );
    assert_eq!(
        // the non-sensitive parameter is left alone
        (false, true, true),
        (
            output.contains("s3cret-webhook"),
            output.contains("[REDACTED]"),
            output.contains("user-1"),
        )
    );
}

#[test]
fn testRedactsSensitiveParameterValuesWithJsonFormatter() {
    // JsonFormatter hands objects straight to json_encode, so nothing normalizes them
    let formatter = redacting(JsonFormatter::default(), RedactingOptions::default());
    let output = format(
        &formatter,
        &log("test", array([("user", sensitive_param_holder())])),
    );
    assert_eq!(
        (false, true),
        (
            output.contains("s3cret-webhook"),
            output.contains(r#""mySecretUrl":"[REDACTED]""#),
        )
    );
}

#[test]
fn testRedactsNonPublicSensitiveParameterLeakedByToString() {
    let formatter = redacting(line("%context%"), RedactingOptions::default());
    let output = format(
        &formatter,
        &log("test", array([("conn", sensitive_dsn_holder())])),
    );
    assert_eq!(
        (false, true),
        (
            output.contains("hunter2"),
            output.contains("Connection([REDACTED])")
        )
    );
}

#[test]
fn testRedactsNonPromotedSensitiveParameterMatchedByPropertyName() {
    let formatter = redacting(line("%context%"), RedactingOptions::default());
    let output = format(
        &formatter,
        &log(
            "test",
            array([("sub", sensitive_non_promoted_holder(true))]),
        ),
    );
    assert_eq!(
        (false, true),
        (
            output.contains("tok-abcdefghij"),
            output.contains("[REDACTED]")
        )
    );
}

#[test]
fn testRedactsSensitiveParameterOnNestedObjectAndInsideArrays() {
    let formatter = redacting(line("%context%"), RedactingOptions::default());
    let list = Value::Array(PhpArray::list([Value::Array(array([(
        "nested",
        sensitive_nesting_holder(),
    )]))]));
    let output = format(&formatter, &log("test", array([("list", list)])));
    assert_eq!(
        (false, true),
        (
            output.contains("s3cret-webhook"),
            output.contains("[REDACTED]")
        )
    );
}

fn interpolated(
    formatter: impl FormatterInterface + 'static,
    message: &'static str,
    token: Value,
    key: &str,
) -> String {
    let formatter = redacting(formatter, RedactingOptions::default());
    let record = PsrLogMessageProcessor::new(None, false)
        .process(log(message, array([(key, token)])))
        .unwrap();
    format(&formatter, &record)
}

#[test]
fn testRedactsSecretAlreadyInterpolatedIntoTheMessage() {
    let output = interpolated(
        line("%message% %context%"),
        "calling api with {token}",
        "tok-supersecret-value".into(),
        "token",
    );
    assert_eq!(
        (false, true),
        (
            output.contains("tok-supersecret-value"),
            output.contains("calling api with [REDACTED]"),
        )
    );
}

#[test]
fn testRedactsSecretInterpolatedIntoTheMessageWhenTheWrappedFormatterHtmlEscapesIt() {
    // HtmlFormatter htmlspecialchars() its output with ENT_NOQUOTES, so a secret containing
    // & < > no longer matches its raw spelling by the time the output sweep runs.
    let output = interpolated(
        HtmlFormatter::new(Some("Y-m-d")),
        "calling api with {token}",
        "tok-a&b<c\"d-supersecret".into(),
        "token",
    );
    assert_eq!(
        (false, false, true),
        (
            output.contains("tok-a&b<c\"d-supersecret"),
            output.contains("tok-a&amp;b&lt;c\"d-supersecret"),
            output.contains("calling api with [REDACTED]"),
        )
    );
}

#[test]
fn testRedactsSecretNestedInAnArrayValueAlreadyInterpolatedIntoTheMessage() {
    // PsrLogMessageProcessor json-encodes array context into the message, so a
    // secret nested under a sensitive key leaks before this formatter runs.
    let output = interpolated(
        line("%message% %context%"),
        "password reset payload: {password}",
        Value::Array(array([("new", "tok-supersecret-value".into())])),
        "password",
    );
    assert_eq!(
        (false, true),
        (
            output.contains("tok-supersecret-value"),
            output.contains("[REDACTED]")
        )
    );
}

#[test]
fn testRedactsSecretEmbeddedInAnExceptionMessage() {
    let formatter = redacting(JsonFormatter::default(), RedactingOptions::default());
    let exception = ThrowableObject::new(Thrown::new(
        "RuntimeException",
        "could not reach https://example.org/s3cret-webhook",
        0,
    ));
    let output = format(
        &formatter,
        &log(
            "test",
            array([
                ("user", sensitive_param_holder()),
                ("exception", exception.object()),
            ]),
        ),
    );
    assert_eq!(
        (false, true),
        (
            output.contains("s3cret-webhook"),
            output.contains("could not reach [REDACTED]")
        )
    );
}

#[test]
fn testRedactsSecretsNeedingJsonEscaping() {
    let formatter = redacting(
        JsonFormatter::default(),
        RedactingOptions {
            sensitive_keys: vec!["password".to_owned()],
            ..RedactingOptions::default()
        },
    );
    let output = format(
        &formatter,
        &log(
            "login failed for pa\"ss\\word-123",
            array([("password", "pa\"ss\\word-123".into())]),
        ),
    );
    assert_eq!(
        // masked key + swept message
        (false, 2),
        (
            output.contains("word-123"),
            output.matches("[REDACTED]").count()
        )
    );
}

#[test]
fn testRedactsSensitiveParameterValueObjects() {
    let formatter = redacting(line("%message% %context%"), RedactingOptions::default());
    let output = format(
        &formatter,
        &log(
            "token was tok-supersecret-value",
            array([(
                "arg",
                SensitiveParameterValue::object("tok-supersecret-value".into()),
            )]),
        ),
    );
    assert!(!output.contains("tok-supersecret-value"), "{output}");
}

#[test]
fn testShortSecretsAreNotSwept() {
    let formatter = redacting(line("%message% %context%"), RedactingOptions::default());
    let output = format(
        &formatter,
        &log("user pass logged in", array([("password", "pass".into())])),
    );
    // the key is still masked, but "pass" is too short to be removed from the message
    assert_eq!(
        (true, true),
        (
            output.contains("user pass logged in"),
            output.contains("[REDACTED]")
        )
    );
}

#[test]
fn testMinSecretLengthIsConfigurable() {
    let formatter = redacting(
        line("%message%"),
        RedactingOptions {
            min_secret_length: 4,
            ..RedactingOptions::default()
        },
    );
    let output = format(
        &formatter,
        &log("user pass logged in", array([("password", "pass".into())])),
    );
    assert!(output.contains("user [REDACTED] logged in"), "{output}");
}

#[test]
fn testSensitiveParameterSupportCanBeDisabled() {
    let formatter = redacting(
        line("%message% %context%"),
        RedactingOptions {
            redact_sensitive_parameters: false,
            ..RedactingOptions::default()
        },
    );
    let output = format(
        &formatter,
        &log(
            "calling https://example.org/s3cret-webhook",
            array([
                ("user", sensitive_param_holder()),
                ("token", "tok-supersecret-value".into()),
            ]),
        ),
    );
    assert_eq!(
        // sensitive keys are still swept from the output, only the objects are left alone
        (true, false),
        (
            output.contains("calling https://example.org/s3cret-webhook"),
            output.contains("tok-supersecret-value"),
        )
    );
}

#[rstest]
#[case::no_constructor(StdClass::object(PhpArray::new()))]
#[case::enum_case(Value::Object(
    EnumCase::new(format!("{NS}SensitiveTestEnum"), "One", Some("one".into())).object()
))]
#[case::anonymous_class(Value::new_object(GenericObject::new(
    "class@anonymous\0/tests/Monolog/Formatter/RedactingFormatterTest.php:378$0",
    array([("secret", "anon-secret-value".into())]),
)))]
#[case::uninitialized_property(sensitive_non_promoted_holder(false))]
fn testHandlesObjectsWithoutUsableConstructors(#[case] object: Value) {
    let formatter = redacting(line("%context%"), RedactingOptions::default());
    let output = formatter
        .format(&log("test", array([("edge", object)])))
        .unwrap();
    assert!(matches!(output, Value::String(_)), "{output:?}");
}

#[test]
fn testRedactsSensitiveParameterInheritedFromAParentClass() {
    let formatter = redacting(line("%context%"), RedactingOptions::default());
    let output = format(
        &formatter,
        &log("test", array([("creds", credentials("ChildCredentials"))])),
    );
    assert_eq!(
        (false, true),
        (
            output.contains("tok-inherited-secret"),
            output.contains("token=[REDACTED]")
        )
    );
}

#[test]
fn testRedactsStringableSecretsAtSensitiveKeys() {
    let formatter = redacting(line("%message% %context%"), RedactingOptions::default());
    let output = format(
        &formatter,
        &log(
            "authenticating with stringable-secret-value",
            array([("token", stringable_secret())]),
        ),
    );
    assert!(!output.contains("stringable-secret-value"), "{output}");
}

#[test]
fn testRedactsStringableSensitiveParameters() {
    let formatter = redacting(line("%context%"), RedactingOptions::default());
    let output = format(
        &formatter,
        &log("test", array([("holder", stringable_secret_holder())])),
    );
    assert_eq!(
        (false, true),
        (
            output.contains("stringable-secret-value"),
            output.contains("auth=[REDACTED]")
        )
    );
}

#[test]
fn testAThrowingToStringDoesNotBreakFormatting() {
    let formatter = redacting(line("%message% %context%"), RedactingOptions::default());
    let output = format(
        &formatter,
        &log(
            "still logged",
            array([("token", Value::new_object(ThrowingStringable))]),
        ),
    );
    assert!(output.contains("still logged"), "{output}");
}

#[test]
fn testGetWrappedFormatter() {
    let inner: SharedFormatter = shared(LineFormatter::default());
    let formatter =
        RedactingFormatter::new(SharedFormatter::clone(&inner), RedactingOptions::default())
            .unwrap();
    assert!(Arc::ptr_eq(
        &inner,
        &formatter.get_wrapped_formatter().unwrap()
    ));
}

#[test]
fn testRedactsSecretContainingInvalidUtf8WhenTheWrappedFormatterHtmlEscapesIt() {
    // HtmlFormatter substitutes invalid UTF-8 with U+FFFD on top of escaping & < >, a spelling
    // neither the raw secret nor its json encoding matches; the message is a Rust `String`, so
    // the secret is repeated in the context
    let secret = PhpString::from(b"tok-caf\xE9&b-supersecret".to_vec());
    let formatter = redacting(
        HtmlFormatter::new(Some("Y-m-d")),
        RedactingOptions::default(),
    );
    let output = format(
        &formatter,
        &log(
            "calling api",
            array([("token", secret.clone().into()), ("copy", secret.into())]),
        ),
    );
    assert_eq!(
        (false, true),
        (
            output.contains("tok-caf\u{FFFD}&amp;b-supersecret"),
            output.contains("<pre>[REDACTED]</pre>")
        ),
        "{output}"
    );
}

/// `provideWrappedFormatters()`.
#[rstest]
#[case::line(shared(line("%message% %context%")))]
#[case::json(shared(JsonFormatter::default()))]
fn testRedactsSensitivePublicPropertiesOfObjects(#[case] inner: SharedFormatter) {
    let user = StdClass::object(array([
        ("name", "bob".into()),
        ("password", "hunter22-secret".into()),
    ]));
    let formatter = RedactingFormatter::new(inner, RedactingOptions::default()).unwrap();
    let output = format(&formatter, &log("login", array([("user", user)])));
    assert_eq!(
        (false, true),
        (output.contains("hunter22-secret"), output.contains("bob")),
        "{output}"
    );
}

/// A `JsonSerializable` class: its public properties and `jsonSerialize()`.
#[derive(Debug)]
struct JsonSerializableObject {
    public: PhpArray,
    serialized: Result<Value, Thrown>,
}

impl PhpObject for JsonSerializableObject {
    fn class(&self) -> &'static str {
        "JsonSerializable@anonymous"
    }

    fn properties(&self) -> PhpArray {
        self.public.clone()
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        Some(self.serialized.clone())
    }
}

#[rstest]
#[case::line(shared(line("%message% %context%")))]
#[case::json(shared(JsonFormatter::default()))]
fn testRedactsSensitiveKeysReturnedByJsonSerialize(#[case] inner: SharedFormatter) {
    let client = Value::new_object(JsonSerializableObject {
        public: PhpArray::new(),
        serialized: Ok(Value::Array(array([
            ("id", 42_i64.into()),
            ("token", "tok_ABCDEFGH123456".into()),
        ]))),
    });
    let formatter = RedactingFormatter::new(inner, RedactingOptions::default()).unwrap();
    let output = format(&formatter, &log("call", array([("client", client)])));
    assert!(!output.contains("tok_ABCDEFGH123456"), "{output}");
}

#[test]
fn testRedactsSensitiveKeysInNestedObjectsWithSensitiveParameterSupportDisabled() {
    let account = StdClass::object(array([(
        "credentials",
        StdClass::object(array([("api_key", "key-abcdef-123456".into())])),
    )]));
    let formatter = redacting(
        JsonFormatter::default(),
        RedactingOptions {
            redact_sensitive_parameters: false,
            ..RedactingOptions::default()
        },
    );
    let output = format(&formatter, &log("test", array([("account", account)])));
    assert!(!output.contains("key-abcdef-123456"), "{output}");
}

/// An inner formatter which does not normalize the context, so only the
/// collection runs `jsonSerialize()`.
#[derive(Debug)]
struct MessageFormatter;

impl FormatterInterface for MessageFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        Ok(record.message.as_str().into())
    }

    fn format_batch(&self, _: &[LogRecord]) -> Result<Value, Thrown> {
        Ok("".into())
    }
}

#[test]
fn testAThrowingJsonSerializeDoesNotBreakCollection() {
    let object = Value::new_object(JsonSerializableObject {
        public: array([("token", "tok-supersecret-value".into())]),
        serialized: Err(Thrown::new("RuntimeException", "nope", 0)),
    });
    let formatter = redacting(MessageFormatter, RedactingOptions::default());
    let output = format(
        &formatter,
        &log("got tok-supersecret-value", array([("o", object)])),
    );
    assert_eq!("got [REDACTED]", output);
}

#[test]
fn testRedactsSecretsWhenTheWrappedFormatterEscapesUnicodeAndSlashes() {
    let mut json = JsonFormatter::default();
    json.normalizer_mut()
        .remove_json_encode_option(JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
    let formatter = redacting(json, RedactingOptions::default());
    let output = format(
        &formatter,
        &log(
            "token is sécret/éé-1234",
            array([("token", "sécret/éé-1234".into())]),
        ),
    );
    assert_eq!(
        (false, 2),
        (
            output.contains("1234"),
            output.matches("[REDACTED]").count()
        ),
        "{output}"
    );
}

#[test]
fn testRedactsMultilineSecretsWhoseLineBreaksTheLineFormatterReplaced() {
    let formatter = redacting(line("%message%"), RedactingOptions::default());
    let output = format(
        &formatter,
        &log(
            "pw: line1\nline2xx",
            array([("password", "line1\nline2xx".into())]),
        ),
    );
    assert_eq!("pw: [REDACTED]", output);
}
