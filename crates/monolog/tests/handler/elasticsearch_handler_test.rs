//! ElasticsearchHandlerTest.php at monolog/monolog e371dd28.
//!
//! PHP builds an elasticsearch-php client and skips every test when no
//! Elasticsearch answers on 127.0.0.1:9200. Here the tests that only
//! need a client object take a test client that answers like
//! elasticsearch-php 8, so they always run; `testConnectionErrors` uses
//! the HTTP client on an unused port, and `testHandleBatchIntegration`
//! is skipped (it returns) without a server, as in PHP.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/ElasticsearchHandlerTest.php

use std::any::Any;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_seldaek_monolog::formatter::{ElasticsearchFormatter, NormalizerFormatter};
use php2rs_seldaek_monolog::handler::elastic_http::ElasticHttpClient;
use php2rs_seldaek_monolog::handler::{
    ElasticsearchClient, ElasticsearchHandler, ElasticsearchOptions, FormattableHandlerInterface,
    HandlerInterface, OpType,
};
use php2rs_seldaek_monolog::{Level, shared};
use rstest::{fixture, rstest};
use ureq::http::Method;

use crate::support::{Record, array, epoch, record};

/// Held by the integration tests, which share the server and its index.
pub static ELASTICSEARCH: Mutex<()> = Mutex::new(());

/// An elasticsearch-php 8 client that answers every bulk request.
#[derive(Debug, Default)]
struct Client8;

impl ElasticsearchClient for Client8 {
    fn bulk(&self, _body: &[Value]) -> Result<Value, Thrown> {
        Ok(Value::Array(array([("errors", false.into())])))
    }
}

/// `$options`: the default handler options.
#[fixture]
fn options() -> ElasticsearchOptions {
    ElasticsearchOptions {
        index: "my_index".to_owned(),
        kind: "doc_type".to_owned(),
        op_type: OpType::Index,
        ..ElasticsearchOptions::default()
    }
}

#[test]
fn testSetFormatter() {
    let handler = ElasticsearchHandler::new(
        Box::new(Client8),
        ElasticsearchOptions::default(),
        Level::Debug,
        true,
    )
    .unwrap();
    let formatter = ElasticsearchFormatter::new("index_new", "type_new");
    handler.set_formatter(shared(formatter)).unwrap();
    let formatter = handler.get_formatter().unwrap();
    let formatter = formatter
        .as_any()
        .and_then(<dyn Any>::downcast_ref::<ElasticsearchFormatter>)
        .unwrap();
    assert_eq!(
        ("index_new", "type_new"),
        (formatter.get_index(), formatter.get_type())
    );
}

#[test]
fn testSetFormatterInvalid() {
    let handler = ElasticsearchHandler::new(
        Box::new(Client8),
        ElasticsearchOptions::default(),
        Level::Debug,
        true,
    )
    .unwrap();
    let formatter = NormalizerFormatter::default();

    let error = handler.set_formatter(shared(formatter)).unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException",
            "ElasticsearchHandler is only compatible with ElasticsearchFormatter".into()
        ),
        (error.class.as_str(), error.message)
    );
}

#[rstest]
fn testOptions(options: ElasticsearchOptions) {
    // the client is an elasticsearch-php 8 client: the type is _doc
    let expected = ElasticsearchOptions {
        index: options.index.clone(),
        kind: "_doc".to_owned(),
        ignore_error: false,
        op_type: options.op_type,
    };

    let handler =
        ElasticsearchHandler::new(Box::new(Client8), options, Level::Debug, true).unwrap();
    assert_eq!(&expected, handler.get_options());
}

#[rstest]
#[case::error(false, Some(("RuntimeException", "Error sending messages to Elasticsearch")))]
#[case::ignored(true, None)]
fn testConnectionErrors(#[case] ignore: bool, #[case] expected_error: Option<(&str, &str)>) {
    let client = ElasticHttpClient::new("http://127.0.0.1:1").unwrap();

    let handler_opts = ElasticsearchOptions {
        ignore_error: ignore,
        ..ElasticsearchOptions::default()
    };
    let handler =
        ElasticsearchHandler::new(Box::new(client), handler_opts, Level::Debug, true).unwrap();

    let result = handler
        .handle(record())
        .map_err(|error| (error.class, error.message));
    assert_eq!(
        expected_error.map_or(Ok(false), |(class, message)| Err((
            class.to_owned(),
            message.into()
        ))),
        result
    );
}

/// Integration test using a localhost Elasticsearch server.
#[rstest]
fn testHandleBatchIntegration(options: ElasticsearchOptions) {
    let _server = ELASTICSEARCH.lock().unwrap();
    let mut context = array([("foo", 7_i64.into())]);
    context.push("bar".into()).unwrap();
    context.insert("class", StdClass::object(PhpArray::new()));
    let msg = Record {
        level: Level::Error,
        message: "log",
        context,
        datetime: Some(epoch()),
        ..Record::default()
    }
    .build();

    let mut expected = msg.to_array();
    expected.insert("datetime", "1970-01-01T00:00:00+00:00".into());
    let mut expected_context = array([("foo", 7_i64.into())]);
    expected_context.push("bar".into()).unwrap();
    expected_context.insert(
        "class",
        Value::Array(array([("stdClass", Value::Array(PhpArray::new()))])),
    );
    expected.insert("context", Value::Array(expected_context));

    let client = ElasticHttpClient::new("http://elastic:changeme@127.0.0.1:9200").unwrap();
    if client
        .request(Method::GET, "/", "application/json", Vec::new())
        .is_err()
    {
        eprintln!("skipped: Could not connect to Elasticsearch on 127.0.0.1:9200");
        return;
    }
    let index = options.index.clone();
    let handler =
        ElasticsearchHandler::new(Box::new(client.clone()), options, Level::Debug, true).unwrap();
    handler.handle_batch(vec![msg]).unwrap();

    // check document id from ES server response
    let info = client.last_response().unwrap().body;
    let document_id = get_created_doc_id(&info).unwrap();

    // retrieve document source from ES and validate
    let document = get_doc_source_from_elastic(&client, &index, &document_id);

    // remove test index from ES
    client
        .request(
            Method::DELETE,
            &format!("/{index}"),
            "application/json",
            Vec::new(),
        )
        .unwrap();

    assert_eq!(Value::Array(expected), document);
}

/// `$array[$key]` of an array value.
fn get(value: &Value, key: &str) -> Value {
    match value {
        Value::Array(array) => array.get(&Key::from(key)).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// `getCreatedDocIdV8($data)`: the last created document id from the
/// ES response.
fn get_created_doc_id(data: &Value) -> Option<String> {
    let items = get(data, "items");
    match get(&get(&get(&items, "0"), "index"), "_id") {
        Value::String(id) => Some(String::from_utf8_lossy(id.as_bytes()).into_owned()),
        _ => None,
    }
}

/// `getDocSourceFromElastic()`: the document by id from Elasticsearch.
fn get_doc_source_from_elastic(
    client: &ElasticHttpClient,
    index: &str,
    document_id: &str,
) -> Value {
    let data = client
        .request(
            Method::GET,
            &format!("/{index}/_doc/{document_id}"),
            "application/json",
            Vec::new(),
        )
        .unwrap()
        .body;
    get(&data, "_source")
}
