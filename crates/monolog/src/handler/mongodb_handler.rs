//! `MongoDBHandler`: inserts each record as a document into a MongoDB
//! collection.
//!
//! PHP takes a mongodb/mongodb `Client` (and gets the collection from
//! it) or the extension's `Manager` (a bulk write per record); both
//! insert one document. Here the client and the collection are the
//! [`MongoDBClient`] and [`MongoDBCollection`] traits. With the
//! `mongodb` feature, the `mongodb` crate's synchronous client and
//! collection implement them.
//!
//! The formatted record goes into BSON as PHP's driver writes a PHP
//! array: a list as a BSON array, any other array as a document, an int
//! as `int32` when it fits and `int64` otherwise, and a
//! [`BsonObject`] as its value. Text that is not UTF-8 is written with
//! U+FFFD where PHP's driver fails.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/MongoDBHandler.php

use std::fmt;

use bson::{Bson, Document};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::formatter::{BsonObject, MongoDBFormatter};
use crate::{LevelSpec, LogRecord, SharedFormatter, shared};

/// A MongoDB collection: `Collection::insertOne()`.
pub trait MongoDBCollection: Send + Sync {
    /// `insertOne($document)`.
    fn insert_one(&self, document: Document) -> Result<(), Thrown>;
}

/// A MongoDB client: `Client::getCollection()`.
pub trait MongoDBClient {
    /// `getCollection($databaseName, $collectionName)`.
    fn get_collection(&self, database: &str, collection: &str) -> Box<dyn MongoDBCollection>;
}

/// `MongoDBHandler`: inserts each record as a document into a MongoDB
/// collection.
pub struct MongoDBHandler {
    base: AbstractHandler,
    collection: Box<dyn MongoDBCollection>,
}

impl fmt::Debug for MongoDBHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MongoDBHandler")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl MongoDBHandler {
    /// `new MongoDBHandler($mongodb, $database, $collection, $level,
    /// $bubble)`.
    pub fn new(
        mongodb: &dyn MongoDBClient,
        database: &str,
        collection: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            collection: mongodb.get_collection(database, collection),
            base: AbstractHandler::new(level, bubble)?,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `close()`: nothing to close.
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    const fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }
}

/// A PHP value as PHP's MongoDB driver writes it into BSON.
pub fn to_bson(value: &Value) -> Bson {
    match value {
        // PHP's driver cannot write a resource; it is null here.
        Value::Null | Value::Resource(_) => Bson::Null,
        Value::Bool(b) => Bson::Boolean(*b),
        Value::Int(i) => i32::try_from(*i).map_or(Bson::Int64(*i), Bson::Int32),
        Value::Float(f) => Bson::Double(*f),
        Value::String(s) => Bson::String(String::from_utf8_lossy(s.as_bytes()).into_owned()),
        Value::Array(array) => array_to_bson(array),
        Value::Object(object) => BsonObject::of(value).map_or_else(
            || Bson::Document(to_document(&object.properties())),
            |bson| bson.0.clone(),
        ),
    }
}

/// A list as a BSON array, any other array as a document.
fn array_to_bson(array: &PhpArray) -> Bson {
    if array.is_list() {
        Bson::Array(array.values().map(to_bson).collect())
    } else {
        Bson::Document(to_document(array))
    }
}

/// An array as a document, its keys as strings.
pub fn to_document(array: &PhpArray) -> Document {
    let mut document = Document::new();
    for (key, value) in array.iter() {
        let key = match key {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        };
        document.insert(key, to_bson(value));
    }
    document
}

impl AbstractProcessingHandler for MongoDBHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(MongoDBFormatter::default()))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let document = match &record.formatted {
            Value::Array(array) => to_document(array),
            Value::Object(object) => to_document(&object.properties()),
            _ => Document::new(),
        };
        self.collection.insert_one(document)
    }
}

processing_handler!(MongoDBHandler, reset = reset_handler);

/// The `mongodb` crate's synchronous client and collection.
#[cfg(feature = "mongodb")]
mod driver {
    use bson::Document;
    use mongodb::sync::{Client, Collection};
    use php2rs_compatibility_tools::value::Thrown;

    use super::{MongoDBClient, MongoDBCollection};

    impl MongoDBCollection for Collection<Document> {
        fn insert_one(&self, document: Document) -> Result<(), Thrown> {
            Self::insert_one(self, document)
                .run()
                .map(|_| ())
                .map_err(|error| {
                    Thrown::new(
                        "MongoDB\\Driver\\Exception\\RuntimeException",
                        error.to_string(),
                        0,
                    )
                })
        }
    }

    impl MongoDBClient for Client {
        fn get_collection(&self, database: &str, collection: &str) -> Box<dyn MongoDBCollection> {
            Box::new(self.database(database).collection::<Document>(collection))
        }
    }
}
