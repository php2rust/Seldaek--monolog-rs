//! CouchDBHandlerTest.php at monolog/monolog d7059e4c. As in PHP, the
//! test is skipped (it passes) when no `CouchDB` answers on
//! localhost:5984.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/CouchDBHandlerTest.php

use monolog::Level;
use monolog::handler::{CouchDBHandler, CouchDBOptions, HandlerInterface};
use php_value::object::StdClass;
use php_value::{PhpArray, PhpString};

use crate::support::{Record, array};

#[test]
fn testHandle() {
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

    let handler = CouchDBHandler::new(CouchDBOptions::default(), Level::Debug, true).unwrap();

    // markTestSkipped('Could not connect to couchdb server on http://localhost:5984')
    let skipped: Result<bool, (String, PhpString)> = Err((
        "RuntimeException".to_owned(),
        "Could not connect to http://localhost:5984/logger".into(),
    ));
    let result = handler
        .handle(record)
        .map_err(|error| (error.class, error.message));
    assert!([Ok(false), skipped].contains(&result), "{result:?}");
}
