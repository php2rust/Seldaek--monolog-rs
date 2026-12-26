//! LogmaticFormatterTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/LogmaticFormatterTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_seldaek_monolog::formatter::{FormatterInterface, LogmaticFormatter};

use crate::support::{get, json_decode, record};

#[test]
fn testFormat() {
    let mut formatter = LogmaticFormatter::default();
    formatter
        .set_hostname("testHostname")
        .set_app_name("testAppname");
    let Value::String(formatted) = formatter.format(&record()).unwrap() else {
        panic!("not a string");
    };
    let formatted_decoded = json_decode(&formatted.to_string_lossy());
    assert_eq!(
        (Value::from("testHostname"), Value::from("testAppname")),
        (
            get(&formatted_decoded, "hostname"),
            get(&formatted_decoded, "appname"),
        )
    );
}
