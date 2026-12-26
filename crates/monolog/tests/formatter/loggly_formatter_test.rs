//! LogglyFormatterTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/LogglyFormatterTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_seldaek_monolog::formatter::{BatchMode, FormatterInterface, LogglyFormatter};

use crate::support::{get, json_decode, record};

#[test]
fn testConstruct() {
    let formatter = LogglyFormatter::default();
    assert_eq!(
        BatchMode::Newlines,
        formatter.json_formatter().get_batch_mode()
    );
    let formatter = LogglyFormatter::new(BatchMode::Json, false);
    assert_eq!(BatchMode::Json, formatter.json_formatter().get_batch_mode());
}

#[test]
fn testFormat() {
    let formatter = LogglyFormatter::default();
    let record = record();
    let Value::String(formatted) = formatter.format(&record).unwrap() else {
        panic!("not a string");
    };
    let formatted_decoded = json_decode(&formatted.to_string_lossy());
    assert_eq!(
        (
            false,
            true,
            Value::from(record.datetime.format("Y-m-d\\TH:i:s.uO"))
        ),
        (
            formatted_decoded.contains_key(&"datetime".into()),
            formatted_decoded.contains_key(&"timestamp".into()),
            get(&formatted_decoded, "timestamp"),
        )
    );
}
