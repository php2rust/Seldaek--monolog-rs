//! ElasticsearchFormatterTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/ElasticsearchFormatterTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::formatter::ElasticsearchFormatter;

use crate::support::{Record, array, epoch};

#[test]
fn testFormat() {
    // Test log message
    let mut context = array([("foo", 7_i64.into())]);
    context.push("bar".into()).unwrap();
    context.insert("class", StdClass::object(PhpArray::new()));
    let msg = Record {
        level: Level::Error,
        message: "log",
        channel: "meh",
        context,
        datetime: Some(epoch()),
        ..Record::default()
    }
    .build();

    // Expected values
    let mut expected = msg.to_array();
    expected.insert("datetime", "1970-01-01T00:00:00+00:00".into());
    let mut expected_context = array([("foo", 7_i64.into())]);
    expected_context.push("bar".into()).unwrap();
    expected_context.insert(
        "class",
        Value::Array(array([("stdClass", Value::Array(PhpArray::new()))])),
    );
    expected.insert("context", Value::Array(expected_context));
    expected.insert("_index", "my_index".into());
    expected.insert("_type", "doc_type".into());

    // Format log message
    let formatter = ElasticsearchFormatter::new("my_index", "doc_type");
    let doc = formatter.format_document(&msg).unwrap();
    assert_eq!(expected, doc);
}

#[test]
fn testGetters() {
    let formatter = ElasticsearchFormatter::new("my_index", "doc_type");
    assert_eq!(
        ("my_index", "doc_type"),
        (formatter.get_index(), formatter.get_type())
    );
}
