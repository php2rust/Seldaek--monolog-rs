//! DoctrineCouchDBHandlerTest.php at monolog/monolog e371dd28. The
//! mocked `CouchDBClient` is a test client that keeps its
//! `postDocument()` calls.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/DoctrineCouchDBHandlerTest.php

#[expect(
    clippy::disallowed_types,
    reason = "the mock is shared with the handler"
)]
use std::sync::Arc;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{CouchDBClient, DoctrineCouchDBHandler, HandlerInterface};

use crate::support::{Record, array};

/// The `CouchDBClient` mock.
#[derive(Debug, Default, Clone)]
struct MockClient {
    documents: Arc<Mutex<Vec<Value>>>,
}

impl CouchDBClient for MockClient {
    fn post_document(&self, data: &Value) -> Result<(), Thrown> {
        self.documents.lock().unwrap().push(data.clone());
        Ok(())
    }
}

#[test]
fn testHandle() {
    let client = MockClient::default();

    let record = Record {
        level: Level::Warning,
        message: "test",
        context: array([
            ("data", StdClass::object(PhpArray::new())),
            ("foo", 34_i64.into()),
        ]),
        ..Record::default()
    }
    .build();

    let expected = array([
        ("message", "test".into()),
        (
            "context",
            Value::Array(array([
                (
                    "data",
                    Value::Array(array([("stdClass", Value::Array(PhpArray::new()))])),
                ),
                ("foo", 34_i64.into()),
            ])),
        ),
        ("level", Level::Warning.value().into()),
        ("level_name", "WARNING".into()),
        ("channel", "test".into()),
        ("datetime", record.datetime.to_string().as_str().into()),
        ("extra", Value::Array(PhpArray::new())),
    ]);

    let handler =
        DoctrineCouchDBHandler::new(Box::new(client.clone()), Level::Debug, true).unwrap();
    handler.handle(record).unwrap();

    assert_eq!(
        vec![Value::Array(expected)],
        client.documents.lock().unwrap().clone()
    );
}
