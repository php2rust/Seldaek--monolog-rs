//! WildfireFormatterTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/WildfireFormatterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::formatter::{FormatterInterface, WildfireFormatter};
use php2rs_seldaek_monolog::{Level, LogRecord};

use crate::support::{Record, array};

fn log_record(context: PhpArray, extra: PhpArray) -> LogRecord {
    Record {
        level: Level::Error,
        message: "log",
        channel: "meh",
        context,
        extra,
        ..Record::default()
    }
    .build()
}

#[test]
fn testDefaultFormat() {
    let record = log_record(
        array([("from", "logger".into())]),
        array([("ip", "127.0.0.1".into())]),
    );
    assert_eq!(
        concat!(
            r#"125|[{"Type":"ERROR","File":"","Line":"","Label":"meh"},"#,
            r#"{"message":"log","context":{"from":"logger"},"extra":{"ip":"127.0.0.1"}}]|"#
        ),
        WildfireFormatter::default()
            .format_message(&record)
            .unwrap()
    );
}

#[test]
fn testFormatWithFileAndLine() {
    let record = log_record(
        array([("from", "logger".into())]),
        array([
            ("ip", "127.0.0.1".into()),
            ("file", "test".into()),
            ("line", 14_i64.into()),
        ]),
    );
    assert_eq!(
        concat!(
            r#"129|[{"Type":"ERROR","File":"test","Line":14,"Label":"meh"},"#,
            r#"{"message":"log","context":{"from":"logger"},"extra":{"ip":"127.0.0.1"}}]|"#
        ),
        WildfireFormatter::default()
            .format_message(&record)
            .unwrap()
    );
}

#[test]
fn testFormatWithoutContext() {
    let record = log_record(PhpArray::new(), PhpArray::new());
    assert_eq!(
        r#"58|[{"Type":"ERROR","File":"","Line":"","Label":"meh"},"log"]|"#,
        WildfireFormatter::default()
            .format_message(&record)
            .unwrap()
    );
}

#[test]
fn testBatchFormatThrowException() {
    let record = log_record(PhpArray::new(), PhpArray::new());
    let thrown = WildfireFormatter::default()
        .format_batch(&[record])
        .unwrap_err();
    assert_eq!("BadMethodCallException", thrown.class);
}

fn row(values: [&str; 3]) -> Value {
    Value::Array(PhpArray::list(values.map(Value::from)))
}

#[test]
fn testTableFormat() {
    let record = Record {
        level: Level::Error,
        message: "table-message",
        channel: "table-channel",
        context: array([(
            "table",
            Value::Array(PhpArray::list([
                row(["col1", "col2", "col3"]),
                row(["val1", "val2", "val3"]),
                row(["foo1", "foo2", "foo3"]),
                row(["bar1", "bar2", "bar3"]),
            ])),
        )]),
        ..Record::default()
    }
    .build();
    assert_eq!(
        r#"171|[{"Type":"TABLE","File":"","Line":"","Label":"table-channel: table-message"},[["col1","col2","col3"],["val1","val2","val3"],["foo1","foo2","foo3"],["bar1","bar2","bar3"]]]|"#,
        WildfireFormatter::default()
            .format_message(&record)
            .unwrap()
    );
}
