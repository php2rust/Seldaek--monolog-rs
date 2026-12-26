//! CouchDBHandlerTest.php at monolog/monolog e371dd28. As in PHP, the
//! test is skipped (it passes) when no `CouchDB` answers on
//! localhost:5984.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/CouchDBHandlerTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpString};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{CouchDBHandler, CouchDBOptions, HandlerInterface};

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
