//! SyslogFormatterTest.php at monolog/monolog e371dd28. `gethostname()`
//! and `getmypid()` are this process's.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/SyslogFormatterTest.php

use std::process;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_seldaek_monolog::formatter::SyslogFormatter;
use php2rs_seldaek_monolog::{Level, LogRecord};
use rstest::rstest;

use crate::support::{array, epoch};

/// The line PHP writes, with its host name and process id.
fn expected(app_name: &str, rest: &str) -> String {
    format!(
        "<11>1 1970-01-01T00:00:00.000000+00:00 {} {app_name} {} meh - ERROR: {rest}\n",
        gethostname::gethostname().to_string_lossy(),
        process::id()
    )
}

#[rstest]
#[case::error(expected("-", "log  "), "log", None, PhpArray::new(), PhpArray::new())]
#[case::info(expected("-", "log  "), "log", None, PhpArray::new(), PhpArray::new())]
#[case::with_app_name(
    expected("my-app", "log  "),
    "log",
    Some("my-app"),
    PhpArray::new(),
    PhpArray::new()
)]
#[case::with_context(
    expected("-", r#"log {"additional-context":"test"} "#),
"log",
    None,
    array([("additional-context", "test".into())]),
    PhpArray::new()
)]
#[case::with_extra(
    expected("-", r#"log  {"userId":1}"#),
"log",
    None,
    PhpArray::new(),
    array([("userId", 1_i64.into())])
)]
#[case::with_line_breaks_in_the_message(
    expected("-", "log <14>1 forged  "),
    "log\n<14>1 forged",
    None,
    PhpArray::new(),
    PhpArray::new()
)]
fn testFormat(
    #[case] expected: String,
    #[case] message: &str,
    #[case] app_name: Option<&str>,
    #[case] context: PhpArray,
    #[case] extra: PhpArray,
) {
    let formatter = app_name.map_or_else(SyslogFormatter::default, SyslogFormatter::new);
    let record = LogRecord::new(epoch(), "meh", Level::Error, message, context).with_extra(extra);
    assert_eq!(expected, formatter.format_line(&record).unwrap());
}
