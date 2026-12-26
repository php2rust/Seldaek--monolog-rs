//! FluentdFormatterTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/FluentdFormatterTest.php

use php2rs_seldaek_monolog::formatter::FluentdFormatter;
use php2rs_seldaek_monolog::{Level, LogRecord};
use rstest::rstest;

use crate::support::{Record, epoch};

#[rstest]
#[case::default(FluentdFormatter::default(), false)]
#[case::without_tag(FluentdFormatter::new(false), false)]
#[case::with_tag(FluentdFormatter::new(true), true)]
fn testConstruct(#[case] formatter: FluentdFormatter, #[case] expected: bool) {
    assert_eq!(expected, formatter.is_using_levels_in_tag());
}

fn record_at_epoch(level: Level) -> LogRecord {
    Record {
        level,
        datetime: Some(epoch()),
        ..Record::default()
    }
    .build()
}

#[test]
fn testFormat() {
    let record = record_at_epoch(Level::Warning);
    assert_eq!(
        r#"["test",0,{"message":"test","context":[],"extra":[],"level":300,"level_name":"WARNING"}]"#,
        FluentdFormatter::default().format_message(&record).unwrap()
    );
}

#[test]
fn testFormatWithTag() {
    let record = record_at_epoch(Level::Error);
    assert_eq!(
        r#"["test.error",0,{"message":"test","context":[],"extra":[]}]"#,
        FluentdFormatter::new(true).format_message(&record).unwrap()
    );
}

#[test]
fn testFormatUsesRfc5424LevelWhenOptedIn() {
    let mut formatter = FluentdFormatter::default();
    formatter.use_rfc5424_level(true);
    assert_eq!(
        r#"["test",0,{"message":"test","context":[],"extra":[],"level":4,"level_name":"WARNING"}]"#,
        formatter
            .format_message(&record_at_epoch(Level::Warning))
            .unwrap()
    );
}
