//! ElasticaHandlerTest.php at monolog/monolog e371dd28.
//!
//! The mocked `Elastica\Client` is a test client that keeps its
//! `addDocuments()` calls. `testConnectionErrors` and the integration
//! test use the HTTP client; the integration test is skipped (it
//! returns) when no Elasticsearch answers on 127.0.0.1:9200, as in PHP.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/ElasticaHandlerTest.php

use std::any::Any;
#[expect(
    clippy::disallowed_types,
    reason = "the mock is shared with the handler"
)]
use std::sync::Arc;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_seldaek_monolog::formatter::{
    ElasticaDocument, ElasticaFormatter, NormalizerFormatter, RedactingFormatter, RedactingOptions,
};
use php2rs_seldaek_monolog::handler::elastic_http::ElasticHttpClient;
use php2rs_seldaek_monolog::handler::{
    ElasticaClient, ElasticaHandler, ElasticaOptions, FormattableHandlerInterface, HandlerInterface,
};
use php2rs_seldaek_monolog::{Level, SharedFormatter, shared};
use rstest::{fixture, rstest};
use ureq::http::Method;

use crate::support::{Record, array, epoch, record};

/// The `Elastica\Client` mock: keeps the documents of each
/// `addDocuments()` call.
#[derive(Debug, Default, Clone)]
struct MockClient {
    calls: Arc<Mutex<Vec<Vec<ElasticaDocument>>>>,
}

impl ElasticaClient for MockClient {
    fn add_documents(&self, documents: &[Value]) -> Result<(), Thrown> {
        let documents = documents
            .iter()
            .map(|document| ElasticaDocument::of(document).unwrap().clone())
            .collect();
        self.calls.lock().unwrap().push(documents);
        Ok(())
    }
}

/// `setUp()`: the base mock Elastica client.
#[fixture]
fn client() -> MockClient {
    MockClient::default()
}

/// `$options`: the default handler options.
#[fixture]
fn options() -> ElasticaOptions {
    ElasticaOptions {
        index: "my_index".to_owned(),
        kind: "doc_type".to_owned(),
        ..ElasticaOptions::default()
    }
}

/// The log message of `testHandle()` and the integration test.
fn message() -> php2rs_seldaek_monolog::LogRecord {
    let mut context = array([("foo", 7_i64.into())]);
    context.push("bar".into()).unwrap();
    context.insert("class", StdClass::object(PhpArray::new()));
    Record {
        level: Level::Error,
        message: "log",
        context,
        datetime: Some(epoch()),
        ..Record::default()
    }
    .build()
}

#[rstest]
fn testHandle(client: MockClient, options: ElasticaOptions) {
    // log message
    let msg = message();

    // format expected result
    let formatter = ElasticaFormatter::new(&options.index, Some(&options.kind));
    let expected = vec![formatter.format_document(&msg).unwrap()];

    // perform tests
    let handler =
        ElasticaHandler::new(Box::new(client.clone()), options, Level::Debug, true).unwrap();
    handler.handle(msg.clone()).unwrap();
    handler.handle_batch(vec![msg]).unwrap();

    assert_eq!(
        vec![expected.clone(), expected],
        client.calls.lock().unwrap().clone()
    );
}

/// The handler's formatter as an [`ElasticaFormatter`].
fn elastica_formatter(formatter: &SharedFormatter) -> Option<&ElasticaFormatter> {
    formatter
        .as_any()
        .and_then(<dyn Any>::downcast_ref::<ElasticaFormatter>)
}

#[rstest]
fn testSetFormatter(client: MockClient) {
    let handler = ElasticaHandler::new(
        Box::new(client),
        ElasticaOptions::default(),
        Level::Debug,
        true,
    )
    .unwrap();
    let formatter = ElasticaFormatter::new("index_new", Some("type_new"));
    handler.set_formatter(shared(formatter)).unwrap();
    let formatter = handler.get_formatter().unwrap();
    let formatter = elastica_formatter(&formatter).unwrap();
    assert_eq!(
        ("index_new", Some("type_new")),
        (formatter.get_index(), formatter.get_type())
    );
}

#[rstest]
fn testSetFormatterAcceptsAWrappedElasticaFormatter(client: MockClient) {
    let handler = ElasticaHandler::new(
        Box::new(client),
        ElasticaOptions::default(),
        Level::Debug,
        true,
    )
    .unwrap();
    let formatter: SharedFormatter = shared(
        RedactingFormatter::new(
            shared(ElasticaFormatter::new("index_new", Some("type_new"))),
            RedactingOptions::default(),
        )
        .unwrap(),
    );
    handler.set_formatter(formatter.clone()).unwrap();

    // the wrapper must be kept, otherwise no redaction would happen
    assert!(Arc::ptr_eq(&formatter, &handler.get_formatter().unwrap()));
}

/// The error of `setFormatter()` with a formatter that is not an
/// Elastica one.
fn set_formatter_error(handler: &ElasticaHandler, formatter: SharedFormatter) -> (String, String) {
    let error = handler.set_formatter(formatter).unwrap_err();
    (
        error.class,
        String::from_utf8_lossy(error.message.as_bytes()).into_owned(),
    )
}

#[rstest]
fn testSetFormatterRejectsAWrappedForeignFormatter(client: MockClient) {
    let handler = ElasticaHandler::new(
        Box::new(client),
        ElasticaOptions::default(),
        Level::Debug,
        true,
    )
    .unwrap();
    let formatter = shared(
        RedactingFormatter::new(
            shared(NormalizerFormatter::default()),
            RedactingOptions::default(),
        )
        .unwrap(),
    );

    assert_eq!(
        (
            "InvalidArgumentException".to_owned(),
            "ElasticaHandler is only compatible with ElasticaFormatter".to_owned()
        ),
        set_formatter_error(&handler, formatter)
    );
}

#[rstest]
fn testSetFormatterInvalid(client: MockClient) {
    let handler = ElasticaHandler::new(
        Box::new(client),
        ElasticaOptions::default(),
        Level::Debug,
        true,
    )
    .unwrap();
    let formatter = shared(NormalizerFormatter::default());

    assert_eq!(
        (
            "InvalidArgumentException".to_owned(),
            "ElasticaHandler is only compatible with ElasticaFormatter".to_owned()
        ),
        set_formatter_error(&handler, formatter)
    );
}

#[rstest]
fn testOptions(client: MockClient, options: ElasticaOptions) {
    let expected = ElasticaOptions {
        index: options.index.clone(),
        kind: options.kind.clone(),
        ignore_error: false,
    };
    let handler = ElasticaHandler::new(Box::new(client), options, Level::Debug, true).unwrap();
    assert_eq!(&expected, handler.get_options());
}

#[rstest]
#[case::error(false, Some(("RuntimeException", "Error sending messages to Elasticsearch")))]
#[case::ignored(true, None)]
fn testConnectionErrors(#[case] ignore: bool, #[case] expected_error: Option<(&str, &str)>) {
    // Point at an unused port so the connection genuinely fails.
    let client = ElasticHttpClient::new("http://127.0.0.1:1").unwrap();
    let handler_opts = ElasticaOptions {
        ignore_error: ignore,
        ..ElasticaOptions::default()
    };
    let handler = ElasticaHandler::new(Box::new(client), handler_opts, Level::Debug, true).unwrap();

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

/// Integration test using a localhost Elasticsearch server version 7+.
#[rstest]
fn testHandleIntegrationNewESVersion(options: ElasticaOptions) {
    let _server = super::elasticsearch_handler_test::ELASTICSEARCH
        .lock()
        .unwrap();
    let msg = message();

    let client = ElasticHttpClient::new("http://elastic:changeme@127.0.0.1:9200").unwrap();
    let index = options.index.clone();
    let handler =
        ElasticaHandler::new(Box::new(client.clone()), options, Level::Debug, true).unwrap();

    // the document stored in Elasticsearch is the normalised record produced
    // by the handler's formatter, so derive the expectation from it
    let formatted = handler.get_formatter().unwrap().format(&msg).unwrap();
    let expected = ElasticaDocument::of(&formatted).unwrap().get_data().clone();

    if handler.handle_batch(vec![msg]).is_err() {
        eprintln!("skipped: Cannot connect to Elastic Search server on localhost");
        return;
    }

    // check document id from ES server response
    let document_id = get_created_doc_id(&client.last_response().unwrap().body).unwrap();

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

/// `getCreatedDocId($response)`: the last created document id from the
/// ES response.
fn get_created_doc_id(data: &Value) -> Option<String> {
    match get(&get(&get(&get(data, "items"), "0"), "index"), "_id") {
        Value::String(id) => Some(String::from_utf8_lossy(id.as_bytes()).into_owned()),
        _ => None,
    }
}

/// `getDocSourceFromElastic()`: the document source by id from
/// Elasticsearch.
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
