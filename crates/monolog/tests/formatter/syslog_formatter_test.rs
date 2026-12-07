//! SyslogFormatterTest.php at monolog/monolog d7059e4c. `gethostname()`
//! and `getmypid()` are this process's.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/SyslogFormatterTest.php

use std::process;

use monolog::formatter::SyslogFormatter;
use monolog::{Level, LogRecord};
use php_value::PhpArray;
use rstest::rstest;

use crate::support::{array, epoch};

/// The line PHP writes, with its host name and process id.
fn expected(app_name: &str, rest: &str) -> String {
    format!(
        "<11>1 1970-01-01T00:00:00.000000+00:00 {} {app_name} {} meh - ERROR: log {rest}\n",
        gethostname::gethostname().to_string_lossy(),
        process::id()
    )
}

#[rstest]
#[case::error(expected("-", " "), None, PhpArray::new(), PhpArray::new())]
#[case::info(expected("-", " "), None, PhpArray::new(), PhpArray::new())]
#[case::with_app_name(
    expected("my-app", " "),
    Some("my-app"),
    PhpArray::new(),
    PhpArray::new()
)]
#[case::with_context(
    expected("-", r#"{"additional-context":"test"} "#),
    None,
    array([("additional-context", "test".into())]),
    PhpArray::new()
)]
#[case::with_extra(
    expected("-", r#" {"userId":1}"#),
    None,
    PhpArray::new(),
    array([("userId", 1_i64.into())])
)]
fn testFormat(
    #[case] expected: String,
    #[case] app_name: Option<&str>,
    #[case] context: PhpArray,
    #[case] extra: PhpArray,
) {
    let formatter = app_name.map_or_else(SyslogFormatter::default, SyslogFormatter::new);
    let record = LogRecord::new(epoch(), "meh", Level::Error, "log", context).with_extra(extra);
    assert_eq!(expected, formatter.format_line(&record).unwrap());
}
