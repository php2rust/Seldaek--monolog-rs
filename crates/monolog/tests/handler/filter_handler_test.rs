//! FilterHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/FilterHandlerTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_seldaek_monolog::handler::{
    AcceptedLevels, FilterHandler, HandlerInterface, Nested, ProcessableHandlerInterface,
};
use php2rs_seldaek_monolog::{Level, SharedHandler};
use rstest::rstest;

use crate::support::{extra, extra_processor, get_record, test_handler};

/// `Level::Info` to `Level::Notice`.
fn info_to_notice() -> AcceptedLevels {
    AcceptedLevels::Range(Level::Info.into(), Level::Notice.into())
}

#[rstest]
#[case::debug(Level::Debug, false)]
#[case::info(Level::Info, true)]
#[case::notice(Level::Notice, true)]
#[case::warning(Level::Warning, false)]
#[case::error(Level::Error, false)]
#[case::critical(Level::Critical, false)]
#[case::alert(Level::Alert, false)]
#[case::emergency(Level::Emergency, false)]
fn testIsHandling(#[case] level: Level, #[case] expected: bool) {
    let handler =
        FilterHandler::new(test_handler() as SharedHandler, info_to_notice(), true).unwrap();
    assert_eq!(handler.is_handling(&get_record(level, "test")), expected);
}

#[test]
fn testHandleProcessOnlyNeededLevels() {
    let test = test_handler();
    let handler =
        FilterHandler::new(test.clone() as SharedHandler, info_to_notice(), true).unwrap();
    let expected = [
        (Level::Debug, false),
        (Level::Info, true),
        (Level::Notice, true),
        (Level::Warning, false),
        (Level::Error, false),
        (Level::Critical, false),
        (Level::Alert, false),
        (Level::Emergency, false),
    ];
    let mut actual = Vec::new();
    for (level, _) in expected {
        handler.handle(get_record(level, "test")).unwrap();
        actual.push((level, test.has_records(level).unwrap()));
    }
    assert_eq!(actual, expected);

    let test = test_handler();
    let levels = AcceptedLevels::List(vec![Level::Info.into(), Level::Error.into()]);
    let handler = FilterHandler::new(test.clone() as SharedHandler, levels, true).unwrap();
    let expected = [
        (Level::Debug, false),
        (Level::Info, true),
        (Level::Notice, false),
        (Level::Error, true),
        (Level::Critical, false),
    ];
    let mut actual = Vec::new();
    for (level, _) in expected {
        handler.handle(get_record(level, "test")).unwrap();
        actual.push((level, test.has_records(level).unwrap()));
    }
    assert_eq!(actual, expected);
}

#[test]
fn testAcceptedLevelApi() {
    let handler = FilterHandler::new(
        test_handler() as SharedHandler,
        AcceptedLevels::default(),
        true,
    )
    .unwrap();
    let levels_expect = [Level::Info, Level::Error];

    handler
        .set_accepted_levels(AcceptedLevels::List(vec![
            Level::Info.into(),
            Level::Error.into(),
        ]))
        .unwrap();
    assert_eq!(handler.get_accepted_levels(), levels_expect);

    handler
        .set_accepted_levels(AcceptedLevels::List(vec!["info".into(), "error".into()]))
        .unwrap();
    assert_eq!(handler.get_accepted_levels(), levels_expect);

    let levels = [Level::Critical, Level::Alert, Level::Emergency];
    handler
        .set_accepted_levels(AcceptedLevels::Range(
            Level::Critical.into(),
            Level::Emergency.into(),
        ))
        .unwrap();
    assert_eq!(handler.get_accepted_levels(), levels);

    handler
        .set_accepted_levels(AcceptedLevels::Range("critical".into(), "emergency".into()))
        .unwrap();
    assert_eq!(handler.get_accepted_levels(), levels);
}

#[test]
fn testHandleUsesProcessors() {
    let test = test_handler();
    let handler = FilterHandler::new(
        test.clone() as SharedHandler,
        AcceptedLevels::default(),
        true,
    )
    .unwrap();
    handler.push_processor(extra_processor("foo", Value::Bool(true)));
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    assert!(test.has_records(Level::Warning).unwrap());
    assert!(extra(&test.get_records()[0], "foo").identical(&Value::Bool(true)));
}

#[test]
fn testHandleRespectsBubble() {
    let test = test_handler();
    let handler =
        FilterHandler::new(test.clone() as SharedHandler, info_to_notice(), false).unwrap();
    assert!(handler.handle(get_record(Level::Info, "test")).unwrap());
    assert!(!handler.handle(get_record(Level::Warning, "test")).unwrap());

    let handler = FilterHandler::new(test as SharedHandler, info_to_notice(), true).unwrap();
    assert!(!handler.handle(get_record(Level::Info, "test")).unwrap());
    assert!(!handler.handle(get_record(Level::Warning, "test")).unwrap());
}

#[test]
fn testHandleWithCallback() {
    let test = test_handler();
    let factory_test = test.clone();
    let handler = FilterHandler::new(
        Nested::factory(move |_| Ok(factory_test.clone() as SharedHandler)),
        info_to_notice(),
        false,
    )
    .unwrap();
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    assert!(!test.has_records(Level::Debug).unwrap());
    assert!(test.has_records(Level::Info).unwrap());
}

#[test]
fn testHandleEmptyBatch() {
    let test = test_handler();
    let handler = FilterHandler::new(
        test.clone() as SharedHandler,
        AcceptedLevels::default(),
        true,
    )
    .unwrap();
    handler.handle_batch(Vec::new()).unwrap();
    assert_eq!(test.get_records().len(), 0);
}

#[test]
fn testResetTestHandler() {
    let test = test_handler();
    let levels = AcceptedLevels::List(vec![Level::Info.into(), Level::Error.into()]);
    let handler = FilterHandler::new(test.clone() as SharedHandler, levels, true).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    assert!(test.has_records(Level::Info).unwrap());
    handler.handle(get_record(Level::Error, "test")).unwrap();
    assert!(test.has_records(Level::Error).unwrap());
    handler.reset();
    assert!(!test.has_records(Level::Info).unwrap());
    assert!(!test.has_records(Level::Info).unwrap());
    assert_eq!(test.get_records().len(), 0);
}

#[test]
fn testHandleBatchUsesProcessors() {
    let test = test_handler();
    let handler =
        FilterHandler::new(test.clone() as SharedHandler, info_to_notice(), true).unwrap();
    handler.push_processor(extra_processor("foo", Value::Bool(true)));
    handler
        .handle_batch(vec![
            get_record(Level::Debug, "test"),
            get_record(Level::Info, "test"),
            get_record(Level::Notice, "test"),
        ])
        .unwrap();
    let records: Vec<(Level, Value)> = test
        .get_records()
        .iter()
        .map(|record| (record.level, extra(record, "foo")))
        .collect();
    assert_eq!(
        vec![
            (Level::Info, Value::Bool(true)),
            (Level::Notice, Value::Bool(true))
        ],
        records
    );
}
