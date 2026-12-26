//! LogMonsterHandlerTest.php at monolog/monolog 3.14.0.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/LogMonsterHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_seldaek_monolog::handler::{HandlerInterface, LogMonsterHandler, TestHandler};
use php2rs_seldaek_monolog::{Level, LevelSpec, SharedHandler};
use rstest::rstest;

use crate::support::{Record, array, get_record, test_handler};

/// `new LogMonsterHandler($test, $hunger, $angerLevel, $channel,
/// $wantsContextChips)`.
fn monster(
    test: &Arc<TestHandler>,
    hunger: i64,
    anger_level: impl Into<LevelSpec>,
    channel: &str,
    wants_context_chips: bool,
) -> LogMonsterHandler {
    LogMonsterHandler::new(
        test.clone() as SharedHandler,
        hunger,
        anger_level,
        channel,
        wants_context_chips,
    )
    .unwrap()
}

#[rstest]
fn testWellFedMonsterStaysQuiet() {
    let test = test_handler();
    let handler = monster(&test, 2, Level::Error, "log-monster", false);
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.close().unwrap();
    assert_eq!(test.get_records().len(), 0);
}

#[rstest]
fn testHungryMonsterGetsAngryOnClose() {
    let test = test_handler();
    let handler = monster(&test, 3, Level::Error, "log-monster", false);
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.close().unwrap();
    let records = test.get_records();
    assert_eq!(
        (
            records.len(),
            records[0].level,
            records[0].context.get(&Key::from("eaten")).cloned(),
            records[0].context.get(&Key::from("hunger")).cloned(),
        ),
        (1, Level::Error, Some(Value::Int(1)), Some(Value::Int(3)))
    );
}

#[rstest]
fn testAngerLevelIsConfigurable() {
    let test = test_handler();
    let handler = monster(&test, 1, Level::Critical, "log-monster", false);
    handler.close().unwrap();
    assert!(test.has_records(Level::Critical).unwrap());
}

#[rstest]
fn testManualFeedSilencesTheMonster() {
    let test = test_handler();
    let handler = monster(&test, 5, Level::Error, "log-monster", false);
    handler.feed();
    handler.close().unwrap();
    assert_eq!(test.get_records().len(), 0);
}

#[rstest]
fn testWantsContextChipsIgnoresPlainRecords() {
    let test = test_handler();
    let handler = monster(&test, 1, Level::Error, "log-monster", true);
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.close().unwrap();
    // a record without context does not count, so the monster goes hungry
    assert!(test.has_records(Level::Error).unwrap());
}

#[rstest]
fn testWantsContextChipsIsSatisfiedByRecordsWithContext() {
    let test = test_handler();
    let handler = monster(&test, 1, Level::Error, "log-monster", true);
    handler
        .handle(
            Record {
                level: Level::Info,
                message: "test",
                context: array([("chocolate", "chips".into())]),
                ..Record::default()
            }
            .build(),
        )
        .unwrap();
    handler.close().unwrap();
    assert_eq!(test.get_records().len(), 0);
}

#[rstest]
fn testResetReArmsTheMonster() {
    let test = test_handler();
    test.set_skip_reset(true);
    let handler = monster(&test, 1, Level::Error, "log-monster", false);
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.reset();
    handler.close().unwrap();
    // after reset the monster is hungry again and never got fed
    assert!(test.has_records(Level::Error).unwrap());
}

#[rstest]
fn testComplaintUsesConfiguredChannel() {
    let test = test_handler();
    let handler = monster(&test, 1, Level::Error, "cookie-jar", false);
    handler.close().unwrap();
    assert_eq!(test.get_records()[0].channel, "cookie-jar");
}

#[rstest]
fn testIsHandlingAlwaysReturnsTrue() {
    let handler = monster(&test_handler(), 1, Level::Error, "log-monster", false);
    assert!(handler.is_handling(&get_record(Level::Debug, "test")));
}
