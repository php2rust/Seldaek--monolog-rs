//! NewRelicHandlerTest.php at monolog/monolog e371dd28. PHP's stub
//! `newrelic_*()` functions, which write the test's static properties,
//! are a test `NewRelicAgent` that keeps the same three values;
//! `StubNewRelicHandlerWithoutExtension` is a handler without an agent.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/NewRelicHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::formatter::LineFormatter;
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, NewRelicAgent, NewRelicHandler, NewRelicOptions,
};
use php2rs_seldaek_monolog::{Level, LevelSpec, LogRecord, shared};
use rstest::{fixture, rstest};

use crate::support::{Record, array};

/// `$appname`, `$customParameters` and `$transactionName`.
#[derive(Debug, Default, Clone)]
struct Stubs {
    appname: Option<String>,
    custom_parameters: PhpArray,
    transaction_name: Option<String>,
}

/// The stub `newrelic_*()` functions.
#[derive(Debug, Default, Clone)]
struct StubAgent {
    stubs: Arc<Mutex<Stubs>>,
}

impl StubAgent {
    fn stubs(&self) -> Stubs {
        self.stubs.lock().unwrap().clone()
    }
}

impl NewRelicAgent for StubAgent {
    fn notice_error(&self, _message: &str, _exception: Option<&Value>) {}

    fn set_appname(&self, name: &str) {
        self.stubs.lock().unwrap().appname = Some(name.to_owned());
    }

    fn name_transaction(&self, name: &str) {
        self.stubs.lock().unwrap().transaction_name = Some(name.to_owned());
    }

    fn add_custom_parameter(&self, key: &str, value: &Value) {
        self.stubs
            .lock()
            .unwrap()
            .custom_parameters
            .insert(key, value.clone());
    }
}

/// `setUp()`.
#[fixture]
fn agent() -> StubAgent {
    StubAgent::default()
}

/// `new StubNewRelicHandler(...)`.
fn stub_handler(
    agent: &StubAgent,
    level: impl Into<LevelSpec>,
    bubble: bool,
    options: NewRelicOptions,
) -> NewRelicHandler {
    NewRelicHandler::new(Some(Box::new(agent.clone())), level, bubble, options).unwrap()
}

/// `new StubNewRelicHandler()`.
fn default_handler(agent: &StubAgent) -> NewRelicHandler {
    stub_handler(agent, Level::Error, true, NewRelicOptions::default())
}

/// `new StubNewRelicHandler(Level::Error, true, self::$appname, true)`.
fn exploding_handler(agent: &StubAgent) -> NewRelicHandler {
    stub_handler(
        agent,
        Level::Error,
        true,
        NewRelicOptions {
            explode_arrays: true,
            ..NewRelicOptions::default()
        },
    )
}

/// `getRecord(Level::Error, $message, $context)`, with extra.
fn error_record(context: PhpArray, extra: PhpArray) -> LogRecord {
    Record {
        level: Level::Error,
        message: "log message",
        context,
        extra,
        ..Record::default()
    }
    .build()
}

fn pairs() -> Value {
    Value::Array(array([
        ("key1", "value1".into()),
        ("key2", "value2".into()),
    ]))
}

#[test]
fn testThehandlerThrowsAnExceptionIfTheNRExtensionIsNotLoaded() {
    let handler =
        NewRelicHandler::new(None, Level::Error, true, NewRelicOptions::default()).unwrap();

    let error = handler
        .handle(error_record(PhpArray::new(), PhpArray::new()))
        .unwrap_err();
    assert_eq!(error.class, "Monolog\\Handler\\MissingExtensionException");
}

#[rstest]
fn testThehandlerCanHandleTheRecord(agent: StubAgent) {
    let handler = default_handler(&agent);
    assert!(
        handler
            .handle(error_record(PhpArray::new(), PhpArray::new()))
            .is_ok()
    );
}

#[rstest]
fn testThehandlerCanAddContextParamsToTheNewRelicTrace(agent: StubAgent) {
    let handler = default_handler(&agent);
    handler
        .handle(error_record(array([("a", "b".into())]), PhpArray::new()))
        .unwrap();
    assert_eq!(
        agent.stubs().custom_parameters,
        array([("context_a", "b".into())])
    );
}

#[rstest]
fn testThehandlerCanAddExplodedContextParamsToTheNewRelicTrace(agent: StubAgent) {
    let handler = exploding_handler(&agent);
    handler
        .handle(error_record(array([("a", pairs())]), PhpArray::new()))
        .unwrap();
    assert_eq!(
        agent.stubs().custom_parameters,
        array([
            ("context_a_key1", "value1".into()),
            ("context_a_key2", "value2".into()),
        ])
    );
}

#[rstest]
fn testThehandlerCanAddExtraParamsToTheNewRelicTrace(agent: StubAgent) {
    let handler = default_handler(&agent);
    handler
        .handle(error_record(PhpArray::new(), array([("c", "d".into())])))
        .unwrap();
    assert_eq!(
        agent.stubs().custom_parameters,
        array([("extra_c", "d".into())])
    );
}

#[rstest]
fn testThehandlerCanAddExplodedExtraParamsToTheNewRelicTrace(agent: StubAgent) {
    let handler = exploding_handler(&agent);
    handler
        .handle(error_record(PhpArray::new(), array([("c", pairs())])))
        .unwrap();
    assert_eq!(
        agent.stubs().custom_parameters,
        array([
            ("extra_c_key1", "value1".into()),
            ("extra_c_key2", "value2".into()),
        ])
    );
}

#[rstest]
fn testThehandlerCanAddExtraContextAndParamsToTheNewRelicTrace(agent: StubAgent) {
    let handler = default_handler(&agent);
    handler
        .handle(error_record(
            array([("a", "b".into())]),
            array([("c", "d".into())]),
        ))
        .unwrap();
    assert_eq!(
        agent.stubs().custom_parameters,
        array([("context_a", "b".into()), ("extra_c", "d".into())])
    );
}

#[rstest]
fn testThehandlerCanHandleTheRecordsFormattedUsingTheLineFormatter(agent: StubAgent) {
    let handler = default_handler(&agent);
    handler
        .set_formatter(shared(LineFormatter::default()))
        .unwrap();
    assert!(
        handler
            .handle(error_record(PhpArray::new(), PhpArray::new()))
            .is_ok()
    );
}

#[rstest]
fn testTheAppNameIsNullByDefault(agent: StubAgent) {
    let handler = default_handler(&agent);
    handler
        .handle(error_record(PhpArray::new(), PhpArray::new()))
        .unwrap();
    assert_eq!(agent.stubs().appname, None);
}

#[rstest]
fn testTheAppNameCanBeInjectedFromtheConstructor(agent: StubAgent) {
    let handler = stub_handler(
        &agent,
        Level::Debug,
        false,
        NewRelicOptions {
            app_name: Some("myAppName".to_owned()),
            ..NewRelicOptions::default()
        },
    );
    handler
        .handle(error_record(PhpArray::new(), PhpArray::new()))
        .unwrap();
    assert_eq!(agent.stubs().appname.as_deref(), Some("myAppName"));
}

#[rstest]
fn testTheAppNameCanBeOverriddenFromEachLog(agent: StubAgent) {
    let handler = stub_handler(
        &agent,
        Level::Debug,
        false,
        NewRelicOptions {
            app_name: Some("myAppName".to_owned()),
            ..NewRelicOptions::default()
        },
    );
    handler
        .handle(error_record(
            array([("appname", "logAppName".into())]),
            PhpArray::new(),
        ))
        .unwrap();
    assert_eq!(agent.stubs().appname.as_deref(), Some("logAppName"));
}

#[rstest]
fn testTheTransactionNameIsNullByDefault(agent: StubAgent) {
    let handler = default_handler(&agent);
    handler
        .handle(error_record(PhpArray::new(), PhpArray::new()))
        .unwrap();
    assert_eq!(agent.stubs().transaction_name, None);
}

#[rstest]
fn testTheTransactionNameCanBeInjectedFromTheConstructor(agent: StubAgent) {
    let handler = stub_handler(
        &agent,
        Level::Debug,
        false,
        NewRelicOptions {
            transaction_name: Some("myTransaction".to_owned()),
            ..NewRelicOptions::default()
        },
    );
    handler
        .handle(error_record(PhpArray::new(), PhpArray::new()))
        .unwrap();
    assert_eq!(
        agent.stubs().transaction_name.as_deref(),
        Some("myTransaction")
    );
}

#[rstest]
fn testTheTransactionNameCanBeOverriddenFromEachLog(agent: StubAgent) {
    let handler = stub_handler(
        &agent,
        Level::Debug,
        false,
        NewRelicOptions {
            transaction_name: Some("myTransaction".to_owned()),
            ..NewRelicOptions::default()
        },
    );
    handler
        .handle(error_record(
            array([("transaction_name", "logTransactName".into())]),
            PhpArray::new(),
        ))
        .unwrap();
    assert_eq!(
        agent.stubs().transaction_name.as_deref(),
        Some("logTransactName")
    );
}
