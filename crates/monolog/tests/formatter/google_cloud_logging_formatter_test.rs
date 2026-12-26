//! GoogleCloudLoggingFormatterTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/GoogleCloudLoggingFormatterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::LogRecord;
use php2rs_seldaek_monolog::formatter::{FormatterInterface, GoogleCloudLoggingFormatter};

use crate::support::{get, json_decode, record};

fn format(record: &LogRecord) -> PhpArray {
    let Value::String(formatted) = GoogleCloudLoggingFormatter::default()
        .format(record)
        .unwrap()
    else {
        panic!("not a string");
    };
    json_decode(&formatted.to_string_lossy())
}

#[test]
fn formatProvidesRfc3339Timestamps() {
    let record = record();
    let formatted_decoded = format(&record);
    assert_eq!(
        (
            false,
            Value::from(record.datetime.format("Y-m-d\\TH:i:s.vP"))
        ),
        (
            formatted_decoded.contains_key(&"datetime".into()),
            get(&formatted_decoded, "time"),
        )
    );
}

#[test]
fn formatIntroducesLogSeverity() {
    let record = record();
    let formatted_decoded = format(&record);
    assert_eq!(
        (false, false, Value::from(record.level.get_name())),
        (
            formatted_decoded.contains_key(&"level".into()),
            formatted_decoded.contains_key(&"level_name".into()),
            get(&formatted_decoded, "severity"),
        )
    );
}
