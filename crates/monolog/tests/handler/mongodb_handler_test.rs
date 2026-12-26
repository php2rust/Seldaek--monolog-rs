//! MongoDBHandlerTest.php at monolog/monolog e371dd28. The mocks of
//! mongodb/mongodb's `Client` and `Collection` are test implementations
//! of `MongoDBClient` and `MongoDBCollection`; the extension's `Manager`
//! is the `mongodb` crate's client (feature `mongodb`). PHP's `TypeError`
//! for a client of another type is a compile error here.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/MongoDBHandlerTest.php

use std::sync::{Arc, Mutex};

use bson::{Bson, Document, doc};
use php2rs_compatibility_tools::value::Thrown;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{
    HandlerInterface, MongoDBClient, MongoDBCollection, MongoDBHandler,
};
use rstest::rstest;

use crate::support::record;

/// The `Collection` mock: keeps the documents of `insertOne()`.
#[derive(Debug, Default, Clone)]
struct MockCollection {
    inserted: Arc<Mutex<Vec<Document>>>,
}

impl MongoDBCollection for MockCollection {
    fn insert_one(&self, document: Document) -> Result<(), Thrown> {
        self.inserted.lock().unwrap().push(document);
        Ok(())
    }
}

/// The `Client` mock: keeps the arguments of `getCollection()`.
#[derive(Debug, Default)]
struct MockClient {
    collection: MockCollection,
    get_collection: Mutex<Vec<(String, String)>>,
}

impl MongoDBClient for MockClient {
    fn get_collection(&self, database: &str, collection: &str) -> Box<dyn MongoDBCollection> {
        self.get_collection
            .lock()
            .unwrap()
            .push((database.to_owned(), collection.to_owned()));
        Box::new(self.collection.clone())
    }
}

#[rstest]
fn testHandleWithLibraryClient() {
    let client = MockClient::default();

    let record = record();
    let seconds: f64 = record.datetime.format("U.u").parse().unwrap();
    #[expect(clippy::cast_possible_truncation, reason = "PHP's (int) cast")]
    let milliseconds = (seconds * 1000.0).floor() as i64;
    let expected = doc! {
        "message": "test",
        "context": Bson::Array(Vec::new()),
        "level": 300,
        "level_name": "WARNING",
        "channel": "test",
        "datetime": bson::DateTime::from_millis(milliseconds),
        "extra": Bson::Array(Vec::new()),
    };

    let handler = MongoDBHandler::new(&client, "db", "collection", Level::Debug, true).unwrap();
    handler.handle(record).unwrap();

    assert_eq!(
        (
            vec![("db".to_owned(), "collection".to_owned())],
            vec![expected]
        ),
        (
            client.get_collection.lock().unwrap().clone(),
            client.collection.inserted.lock().unwrap().clone()
        )
    );
}

/// Without a MongoDB server on `localhost:27017` the handler fails and
/// PHP skips the test; here it passes either way. The server selection
/// timeout is 2 seconds, so that the test does not wait the driver's 30.
#[cfg(feature = "mongodb")]
#[rstest]
fn testHandleWithDriverManager() {
    use mongodb::sync::Client;

    let manager =
        Client::with_uri_str("mongodb://localhost:27017/?serverSelectionTimeoutMS=2000").unwrap();
    let handler = MongoDBHandler::new(&manager, "test", "monolog", Level::Debug, true).unwrap();

    let result = handler.handle(record());

    assert!(
        result
            .as_ref()
            .err()
            .is_none_or(|e| e.class.as_str() == "MongoDB\\Driver\\Exception\\RuntimeException")
    );
}
