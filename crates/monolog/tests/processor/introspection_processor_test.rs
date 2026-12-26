//! IntrospectionProcessorTest.php at monolog/monolog 3.14.0.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/IntrospectionProcessorTest.php
//!
//! PHP's `Acme` namespace is the `acme` module here. PHPUnit's
//! `TestCase::runTest()`, which calls the test method, is the
//! [`TestCase::run_test`] function, so that the processor finds the same
//! frame above the test.

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::handler::{ProcessableHandlerInterface, TestHandler};
use php2rs_seldaek_monolog::processor::{IntrospectionProcessor, ProcessorInterface};
use php2rs_seldaek_monolog::{Level, LogRecord};
use rstest::rstest;

use crate::support::{get_record, record};

/// `namespace Acme;`
mod acme {
    use php2rs_seldaek_monolog::LogRecord;
    use php2rs_seldaek_monolog::handler::{HandlerInterface, TestHandler};

    /// `Acme\Tester`.
    pub struct Tester;

    impl Tester {
        /// `test($handler, $record)`: the line of the `handle()` call.
        #[expect(
            clippy::unused_self,
            reason = "PHP's Tester::test() is an instance method"
        )]
        pub fn test(&self, handler: &TestHandler, record: LogRecord) -> u32 {
            let line = line!() + 1;
            handler.handle(record).unwrap();
            line
        }
    }

    /// `Acme\tester($handler, $record)`: the line of the `handle()` call.
    pub fn tester(handler: &TestHandler, record: LogRecord) -> u32 {
        let line = line!() + 1;
        handler.handle(record).unwrap();
        line
    }
}

/// PHPUnit's `TestCase`.
struct TestCase;

impl TestCase {
    /// `runTest()`: calls the test method.
    fn run_test<R>(test: impl FnOnce() -> R) -> R {
        test()
    }
}

/// `getHandler()`.
fn get_handler() -> TestHandler {
    let processor = IntrospectionProcessor::default();
    let handler = TestHandler::default();
    handler.push_processor(Arc::new(processor));
    handler
}

/// `__FILE__`, as the Rust stack gives it.
fn this_file() -> String {
    format!(
        "{}/tests/processor/introspection_processor_test.rs",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// The record's `extra` values for `file`, `line`, `class` and
/// `function`.
fn source(record: &LogRecord) -> (Value, Value, Value, Value) {
    let extra = |key: &str| record.extra.get(&key.into()).cloned().unwrap_or_default();
    (
        extra("file"),
        extra("line"),
        extra("class"),
        extra("function"),
    )
}

/// The `extra` that the processor adds when `TestCase::run_test()` calls
/// it through the test.
fn run_test_extra() -> PhpArray {
    let mut extra = PhpArray::new();
    extra.insert("file", Value::Null);
    extra.insert("line", Value::Null);
    extra.insert("class", format!("{}::TestCase", module_path!()).into());
    extra.insert("callType", "::".into());
    extra.insert("function", "run_test".into());
    extra
}

#[rstest]
fn testProcessorFromClass() {
    let handler = get_handler();
    let tester = acme::Tester;
    let line = tester.test(&handler, record());
    let records = handler.get_records();
    assert_eq!(
        source(&records[0]),
        (
            Value::from(this_file()),
            Value::Int(line.into()),
            Value::from(format!("{}::acme::Tester", module_path!())),
            Value::from("test"),
        )
    );
}

#[rstest]
fn testProcessorFromFunc() {
    let handler = get_handler();
    let line = acme::tester(&handler, record());
    let records = handler.get_records();
    assert_eq!(
        source(&records[0]),
        (
            Value::from(this_file()),
            Value::Int(line.into()),
            Value::Null,
            Value::from(format!("{}::acme::tester", module_path!())),
        )
    );
}

#[rstest]
fn testLevelTooLow() {
    let input = get_record(Level::Debug, "test");
    let expected = input.clone();
    let processor = IntrospectionProcessor::new(Level::Critical, Vec::new(), 0).unwrap();
    let actual = TestCase::run_test(|| processor.process(input).unwrap());
    assert_eq!(actual, expected);
}

#[rstest]
#[case::testLevelEqual(Level::Critical)]
#[case::testLevelHigher(Level::Emergency)]
fn level_at_or_above(#[case] level: Level) {
    let input = get_record(level, "test");
    let mut expected = input.clone();
    expected.extra = run_test_extra();
    let processor = IntrospectionProcessor::new(Level::Critical, Vec::new(), 0).unwrap();
    let actual = TestCase::run_test(|| processor.process(input).unwrap());
    assert_eq!(actual, expected);
}
