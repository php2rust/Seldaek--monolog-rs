//! DynamoDbHandlerTest.php at monolog/monolog e371dd28. The
//! `DynamoDbClient` mock is a test `DynamoDbClient` that keeps its
//! `putItem()` calls; the item is marshaled as with aws-sdk-php 3.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/DynamoDbHandlerTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_seldaek_monolog::formatter::{FormatterInterface, ScalarFormatter};
use php2rs_seldaek_monolog::handler::{
    AttributeValue, DynamoDbClient, DynamoDbHandler, FormattableHandlerInterface, HandlerInterface,
    Item,
};
use php2rs_seldaek_monolog::{Level, LogRecord};
use rstest::{fixture, rstest};

use crate::support::record;

/// The client mock.
#[derive(Debug, Default, Clone)]
struct MockClient {
    put_items: Arc<Mutex<Vec<(String, Item)>>>,
}

impl DynamoDbClient for MockClient {
    fn put_item(&self, table: &str, item: Item) -> Result<(), Thrown> {
        self.put_items
            .lock()
            .unwrap()
            .push((table.to_owned(), item));
        Ok(())
    }
}

/// `setUp()`.
#[fixture]
fn client() -> MockClient {
    MockClient::default()
}

/// The formatter mock: `format()` answers `['foo' => 1, 'bar' => 2]` and
/// keeps its records.
#[derive(Debug, Default)]
struct MockFormatter {
    formatted: Mutex<Vec<LogRecord>>,
}

impl FormatterInterface for MockFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.formatted.lock().unwrap().push(record.clone());
        let mut formatted = PhpArray::new();
        formatted.insert("foo", 1.into());
        formatted.insert("bar", 2.into());
        Ok(Value::Array(formatted))
    }

    fn format_batch(&self, _records: &[LogRecord]) -> Result<Value, Thrown> {
        Ok(Value::Null)
    }
}

#[rstest]
fn testGetFormatter(client: MockClient) {
    let handler = DynamoDbHandler::new(Box::new(client), "foo", Level::Debug, true).unwrap();
    let formatter = handler.get_formatter().unwrap();

    assert!(
        formatter
            .as_any()
            .and_then(<dyn Any>::downcast_ref::<ScalarFormatter>)
            .is_some()
    );
}

#[rstest]
fn testHandle(client: MockClient) {
    let record = record();
    let formatter = Arc::new(MockFormatter::default());
    let handler =
        DynamoDbHandler::new(Box::new(client.clone()), "foo", Level::Debug, true).unwrap();
    handler.set_formatter(formatter.clone()).unwrap();

    handler.handle(record.clone()).unwrap();

    let expected_item = vec![
        ("foo".to_owned(), AttributeValue::N("1".to_owned())),
        ("bar".to_owned(), AttributeValue::N("2".to_owned())),
    ];
    assert_eq!(
        (vec![record], vec![("foo".to_owned(), expected_item)]),
        (
            formatter.formatted.lock().unwrap().clone(),
            client.put_items.lock().unwrap().clone()
        )
    );
}
