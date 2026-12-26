//! FlowdockFormatterTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/FlowdockFormatterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::formatter::{FlowdockFormatter, FormatterInterface};
use rstest::{fixture, rstest};

use crate::support::{array, get_record, record};

#[fixture]
fn formatter() -> FlowdockFormatter {
    FlowdockFormatter::new("test_source", "source@test.com")
}

#[rstest]
fn testFormat(formatter: FlowdockFormatter) {
    let expected = array([
        ("source", "test_source".into()),
        ("from_address", "source@test.com".into()),
        ("subject", "in test_source: WARNING - test".into()),
        ("content", "test".into()),
        (
            "tags",
            Value::Array(PhpArray::list([
                "#logs".into(),
                "#warning".into(),
                "#test".into(),
            ])),
        ),
        ("project", "test_source".into()),
    ]);
    assert_eq!(Value::Array(expected), formatter.format(&record()).unwrap());
}

#[rstest]
fn testFormatBatch(formatter: FlowdockFormatter) {
    let records = [
        get_record(Level::Warning, "test"),
        get_record(Level::Debug, "test"),
    ];
    let Value::Array(formatted) = formatter.format_batch(&records).unwrap() else {
        panic!("not an array");
    };
    let has_from_address = |index: i64| {
        matches!(
            formatted.get(&index.into()),
            Some(Value::Array(entry)) if entry.contains_key(&"from_address".into())
        )
    };
    assert_eq!((true, true), (has_from_address(0), has_from_address(1)));
}
