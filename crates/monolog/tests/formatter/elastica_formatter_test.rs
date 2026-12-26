//! ElasticaFormatterTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/ElasticaFormatterTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::formatter::{ElasticaDocument, ElasticaFormatter, FormatterInterface};

use crate::support::{Record, array, epoch};

#[test]
fn testFormat() {
    // test log message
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

    // expected values
    let mut expected = msg.to_array();
    expected.insert("datetime", "1970-01-01T00:00:00.000000+00:00".into());
    let mut expected_context = array([("foo", 7_i64.into())]);
    expected_context.push("bar".into()).unwrap();
    expected_context.insert(
        "class",
        Value::Array(array([("stdClass", Value::Array(PhpArray::new()))])),
    );
    expected.insert("context", Value::Array(expected_context));

    // format log message
    let formatter = ElasticaFormatter::new("my_index", Some("doc_type"));
    let doc = formatter.format(&msg).unwrap();
    let doc = ElasticaDocument::of(&doc).unwrap();

    // Document parameters and data values
    assert_eq!(("my_index", &expected), (doc.get_index(), doc.get_data()));
}

#[test]
fn testGetters() {
    let formatter = ElasticaFormatter::new("my_index", Some("doc_type"));
    assert_eq!(
        ("my_index", Some("doc_type")),
        (formatter.get_index(), formatter.get_type())
    );
}
