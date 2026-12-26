//! FingersCrossedHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/FingersCrossedHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_php_fig_log::LogLevel;
use php2rs_seldaek_monolog::handler::fingers_crossed::{
    ActivationStrategyInterface, ChannelLevelActivationStrategy, ErrorLevelActivationStrategy,
};
use php2rs_seldaek_monolog::handler::{
    Activation, FingersCrossedHandler, FingersCrossedOptions, HandlerInterface, Nested,
    ProcessableHandlerInterface, TestHandler,
};
use php2rs_seldaek_monolog::{Level, LogRecord, SharedHandler, shared};

use crate::support::{Record, extra, extra_processor, get_record, test_handler};

/// `new FingersCrossedHandler($test, ...$options)`.
fn handler(test: &Arc<TestHandler>, options: &FingersCrossedOptions) -> FingersCrossedHandler {
    FingersCrossedHandler::with_options(test.clone() as SharedHandler, options).unwrap()
}

/// `new FingersCrossedHandler($test, $activationStrategy)`.
fn activated_by(test: &Arc<TestHandler>, activation: Activation) -> FingersCrossedHandler {
    handler(
        test,
        &FingersCrossedOptions {
            activation,
            ..FingersCrossedOptions::default()
        },
    )
}

/// A strategy as an [`Activation`].
fn strategy(strategy: impl ActivationStrategyInterface + 'static) -> Activation {
    Activation::Strategy(shared(strategy))
}

/// `getRecord(Level::Debug, channel: 'othertest')`.
fn other_channel_record() -> LogRecord {
    Record {
        level: Level::Debug,
        channel: "othertest",
        ..Record::default()
    }
    .build()
}

#[test]
fn testHandleBuffers() {
    let test = test_handler();
    let handler = FingersCrossedHandler::new(test.clone() as SharedHandler);
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    assert!(!test.has_records(Level::Debug).unwrap());
    assert!(!test.has_records(Level::Info).unwrap());
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    handler.close().unwrap();
    assert!(test.has_records(Level::Info).unwrap());
    assert_eq!(test.get_records().len(), 3);
}

#[test]
fn testHandleStopsBufferingAfterTrigger() {
    let test = test_handler();
    let handler = FingersCrossedHandler::new(test.clone() as SharedHandler);
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.close().unwrap();
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(test.has_records(Level::Debug).unwrap());
}

#[test]
fn testHandleResetBufferingAfterReset() {
    let test = test_handler();
    test.set_skip_reset(true);
    let handler = FingersCrossedHandler::new(test.clone() as SharedHandler);
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.reset();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.close().unwrap();
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(test.has_records(Level::Debug).unwrap());
    assert!(!test.has_records(Level::Info).unwrap());
}

#[test]
fn testHandleResetBufferingAfterBeingTriggeredWhenStopBufferingIsDisabled() {
    let test = test_handler();
    let handler = handler(
        &test,
        &FingersCrossedOptions {
            activation: Level::Warning.into(),
            buffer_size: 0,
            bubble: false,
            stop_buffering: false,
            passthru_level: None,
        },
    );
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.close().unwrap();
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(test.has_records(Level::Debug).unwrap());
    assert!(!test.has_records(Level::Info).unwrap());
}

#[test]
fn testHandleBufferLimit() {
    let test = test_handler();
    let handler = handler(
        &test,
        &FingersCrossedOptions {
            activation: Level::Warning.into(),
            buffer_size: 2,
            ..FingersCrossedOptions::default()
        },
    );
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(test.has_records(Level::Info).unwrap());
    assert!(!test.has_records(Level::Debug).unwrap());
}

#[test]
fn testHandleWithCallback() {
    let test = test_handler();
    let factory_test = test.clone();
    let handler = FingersCrossedHandler::new(Nested::factory(move |_| {
        Ok(factory_test.clone() as SharedHandler)
    }));
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    assert!(!test.has_records(Level::Debug).unwrap());
    assert!(!test.has_records(Level::Info).unwrap());
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert!(test.has_records(Level::Info).unwrap());
    assert_eq!(test.get_records().len(), 3);
}

#[test]
fn testIsHandlingAlways() {
    let test = test_handler();
    let handler = activated_by(&test, Level::Error.into());
    assert!(handler.is_handling(&get_record(Level::Debug, "test")));
}

#[test]
fn testErrorLevelActivationStrategy() {
    let test = test_handler();
    let handler = activated_by(
        &test,
        strategy(ErrorLevelActivationStrategy::from(Level::Warning)),
    );
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    assert!(!test.has_records(Level::Debug).unwrap());
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert!(test.has_records(Level::Debug).unwrap());
    assert!(test.has_records(Level::Warning).unwrap());
}

#[test]
fn testErrorLevelActivationStrategyWithPsrLevel() {
    let test = test_handler();
    let handler = activated_by(
        &test,
        strategy(ErrorLevelActivationStrategy::new("warning").unwrap()),
    );
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    assert!(!test.has_records(Level::Debug).unwrap());
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert!(test.has_records(Level::Debug).unwrap());
    assert!(test.has_records(Level::Warning).unwrap());
}

#[test]
fn testOverrideActivationStrategy() {
    let test = test_handler();
    let handler = activated_by(
        &test,
        strategy(ErrorLevelActivationStrategy::new("warning").unwrap()),
    );
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    assert!(!test.has_records(Level::Debug).unwrap());
    handler.activate().unwrap();
    assert!(test.has_records(Level::Debug).unwrap());
    handler.handle(get_record(Level::Info, "test")).unwrap();
    assert!(test.has_records(Level::Info).unwrap());
}

#[test]
fn testChannelLevelActivationStrategy() {
    let test = test_handler();
    let handler = activated_by(
        &test,
        strategy(
            ChannelLevelActivationStrategy::new(
                Level::Error,
                [("othertest".to_owned(), Level::Debug)],
            )
            .unwrap(),
        ),
    );
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert!(!test.has_records(Level::Warning).unwrap());
    handler.handle(other_channel_record()).unwrap();
    assert!(test.has_records(Level::Debug).unwrap());
    assert!(test.has_records(Level::Warning).unwrap());
}

#[test]
fn testChannelLevelActivationStrategyWithPsrLevels() {
    let test = test_handler();
    let handler = activated_by(
        &test,
        strategy(
            ChannelLevelActivationStrategy::new("error", [("othertest".to_owned(), "debug")])
                .unwrap(),
        ),
    );
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert!(!test.has_records(Level::Warning).unwrap());
    handler.handle(other_channel_record()).unwrap();
    assert!(test.has_records(Level::Debug).unwrap());
    assert!(test.has_records(Level::Warning).unwrap());
}

#[test]
fn testHandleUsesProcessors() {
    let test = test_handler();
    let handler = activated_by(&test, Level::Info.into());
    handler.push_processor(extra_processor("foo", Value::Bool(true)));
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(extra(&test.get_records()[0], "foo").identical(&Value::Bool(true)));
}

/// `testPassthruOnClose` and `testPsrLevelPassthruOnClose`.
fn passthru_on_close(passthru_level: php2rs_seldaek_monolog::LevelSpec) {
    let test = test_handler();
    let handler = handler(
        &test,
        &FingersCrossedOptions {
            activation: strategy(ErrorLevelActivationStrategy::from(Level::Warning)),
            passthru_level: Some(passthru_level),
            ..FingersCrossedOptions::default()
        },
    );
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.handle(get_record(Level::Notice, "test")).unwrap();
    handler.close().unwrap();
    assert!(!test.has_records(Level::Debug).unwrap());
    assert!(test.has_records(Level::Info).unwrap());
    assert!(test.has_records(Level::Notice).unwrap());
}

#[test]
fn testPassthruOnClose() {
    passthru_on_close(Level::Info.into());
}

#[test]
fn testPsrLevelPassthruOnClose() {
    passthru_on_close(LogLevel::Info.into());
}
