//! LoggerTest.php at graylog2/gelf-php 2.0.2. The mocked publisher is
//! [`MockPublisher`], which runs the test's validator on the message it
//! is given and counts its calls; `expects($this->once())` is checked at
//! the end of each test.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/LoggerTest.php

use std::sync::{Arc, Mutex};
use std::{fmt, thread};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{
    PhpArray, PhpObject, PhpString, Thrown, Value, php_array, stream,
};
use php2rs_graylog2_gelf_php::{Logger, MessageInterface, PublisherInterface, SharedPublisher};
use php2rs_php_fig_log::{LogLevel, LoggerInterface};
use rstest::rstest;

type Validator = Box<dyn Fn(&dyn MessageInterface) + Send + Sync>;

/// `createMock(PublisherInterface::class)`: `publish()` runs the
/// validator, if there is one.
#[derive(Default)]
struct MockPublisher {
    validator: Mutex<Option<Validator>>,
    calls: Mutex<usize>,
}

impl fmt::Debug for MockPublisher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MockPublisher")
    }
}

impl PublisherInterface for MockPublisher {
    fn publish(&self, message: &dyn MessageInterface) -> Result<(), Thrown> {
        *self.calls.lock().unwrap() += 1;
        if let Some(validator) = self.validator.lock().unwrap().as_ref() {
            validator(message);
        }
        Ok(())
    }
}

/// The publisher and the logger of `setUp()`.
struct Fixture {
    publisher: Arc<MockPublisher>,
    logger: Logger,
}

/// `setUp()`.
fn set_up() -> Fixture {
    let publisher = Arc::new(MockPublisher::default());
    let logger = Logger::new(Some(publisher.clone() as SharedPublisher), PhpArray::new()).unwrap();
    Fixture { publisher, logger }
}

impl Fixture {
    /// `validatePublish($validator)`: `publish()` is expected once.
    fn validate_publish(&self, validator: impl Fn(&dyn MessageInterface) + Send + Sync + 'static) {
        *self.publisher.validator.lock().unwrap() = Some(Box::new(validator));
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let expected = usize::from(self.publisher.validator.lock().unwrap().is_some());
        if expected == 1 && !thread::panicking() {
            assert_eq!(1, *self.publisher.calls.lock().unwrap(), "publish() calls");
        }
    }
}

#[test]
fn testPublisher() {
    let mut fixture = set_up();
    let publisher: SharedPublisher = fixture.publisher.clone();
    assert!(Arc::ptr_eq(&publisher, &fixture.logger.get_publisher()));

    let new_publisher: SharedPublisher = Arc::new(MockPublisher::default());
    fixture.logger.set_publisher(Arc::clone(&new_publisher));
    assert!(Arc::ptr_eq(&new_publisher, &fixture.logger.get_publisher()));
}

#[test]
fn testSimpleLog() {
    let fixture = set_up();
    fixture.validate_publish(|message| {
        assert_eq!(Some(PhpString::from("test")), message.get_short_message());
        assert_eq!(LogLevel::Alert.as_str(), message.get_level().unwrap());
    });

    fixture.logger.log(LogLevel::Alert, "test", Vec::new());
}

#[test]
fn testLogContext() {
    let fixture = set_up();
    let additional = php_array!["test" => "bar", "abc" => "buz"];
    let expected = additional.clone();
    fixture.validate_publish(move |message| {
        assert_eq!(
            Some(PhpString::from("foo bar")),
            message.get_short_message()
        );
        assert_eq!(expected, message.get_all_additionals());
    });

    fixture
        .logger
        .log_value(LogLevel::Notice.as_str(), "foo {test}", &additional)
        .unwrap();
}

/// The anonymous `Stringable` class of the data provider.
#[derive(Debug)]
struct ToString;

impl PhpObject for ToString {
    fn class(&self) -> &'static str {
        "Stringable@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some("toString".into())
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

/// `providerLogContextWithStructuralValues()`.
fn context_value(name: &str) -> Value {
    match name {
        "array" => Value::Array(php_array!["bar" => "buz"]),
        "boolTrue" => Value::Bool(true),
        "boolFalse" => Value::Bool(false),
        "integer" => Value::Int(123),
        "float" => Value::Float(123.456),
        "object" => StdClass::object(php_array!["prop1" => "val1"]),
        "toString" => Value::new_object(ToString),
        "resource" => Value::Resource(stream::fopen(b"php://memory", b"r").unwrap().unwrap()),
        "null" => Value::Null,
        _ => unreachable!("no data set {name}"),
    }
}

/// @see <https://github.com/bzikarsky/gelf-php/issues/50>
#[rstest]
#[case::array("array", Value::from("{\"bar\":\"buz\"}"))]
#[case::boolTrue("boolTrue", Value::from("true"))]
#[case::boolFalse("boolFalse", Value::from("false"))]
#[case::integer("integer", Value::Int(123))]
#[case::float("float", Value::Float(123.456))]
#[case::object("object", Value::from("[object (stdClass)]"))]
#[case::toString("toString", Value::from("toString"))]
#[case::resource("resource", Value::from("[resource]"))]
#[case::null("null", Value::from("NULL"))]
fn testLogContextWithStructuralValues(#[case] data_set: &str, #[case] expected: Value) {
    let fixture = set_up();
    let additional = php_array!["context" => context_value(data_set)];
    fixture.validate_publish(move |message| {
        // Use Message::toArray() as it filters invalid values
        let r#final = message.to_array().unwrap();
        let Some(actual) = r#final.get(&"_context".into()) else {
            panic!("Expected context key missing");
        };

        // Only scalar values are allowed, with exception of boolean
        assert!(
            matches!(actual, Value::Int(_) | Value::Float(_) | Value::String(_)),
            "Unexpected context value of type: {actual:?}"
        );
        assert!(expected.identical(actual), "{expected:?} !== {actual:?}");
    });

    // Log message length must exceed longest context key length + 2
    // to cause strtr() in Logger::interpolate() to throw notices for nested arrays
    fixture
        .logger
        .log_value(LogLevel::Notice.as_str(), "test message", &additional)
        .unwrap();
}

/// `new Exception($message, $code)`, thrown at `$file:$line`.
#[derive(Debug)]
struct Exception {
    message: &'static str,
    code: i64,
    file: &'static str,
    line: u32,
}

impl PhpObject for Exception {
    fn class(&self) -> &'static str {
        "Exception"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(
            format!(
                "Exception: {} in {}:{}\nStack trace:\n#0 {{main}}",
                self.message, self.file, self.line
            )
            .into(),
        )
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn instance_of(&self, class: &str) -> bool {
        ["Exception", "Throwable", "Stringable"]
            .iter()
            .any(|name| name.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => self.message.into(),
            "getcode" => Value::Int(self.code),
            "getfile" => self.file.into(),
            "getline" => Value::Int(i64::from(self.line)),
            "gettraceasstring" => "#0 {main}".into(),
            "getprevious" => Value::Null,
            _ => return None,
        }))
    }
}

#[test]
fn testLogException() {
    let fixture = set_up();
    // the line of the throw statement
    let (file, line) = (file!(), line!() + 1);
    let e = Exception {
        message: "test-message",
        code: 123,
        file,
        line,
    };
    fixture.validate_publish(move |message| {
        let full_message = message
            .get_full_message()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert!(full_message.contains("test-message"), "{full_message}");
        assert!(full_message.contains("Exception"), "{full_message}");
        assert_eq!(
            Value::Int(i64::from(line)),
            message.get_additional("line").unwrap()
        );
        assert_eq!(Value::from(file), message.get_additional("file").unwrap());
    });

    fixture
        .logger
        .log_value(
            LogLevel::Alert.as_str(),
            e.message,
            &php_array!["exception" => Value::new_object(e)],
        )
        .unwrap();
}

/// @see <https://github.com/bzikarsky/gelf-php/issues/9>
#[test]
fn testStringZeroMessage() {
    let fixture = set_up();
    fixture.validate_publish(|message| {
        assert_eq!(Some(PhpString::from("0")), message.get_short_message());
    });

    fixture.logger.info("0", Vec::new());
}

#[test]
fn testDefaultContext() {
    let mut fixture = set_up();
    fixture
        .logger
        .set_default_context(php_array!["defaultFoo" => "bar", "defaultBar" => "foo"]);
    fixture.validate_publish(|message| {
        assert_eq!(
            Value::from("bar"),
            message.get_additional("defaultFoo").unwrap()
        );
        assert_eq!(
            Value::from("baz"),
            message.get_additional("defaultBar").unwrap()
        );
    });

    fixture
        .logger
        .log_value(5, "test", &php_array!["defaultBar" => "baz"])
        .unwrap();
}
