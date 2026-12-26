//! PHPConsoleHandlerTest.php at monolog/monolog 3.14.0. PHP mocks the
//! connector and its dispatchers; here the connector is a real one for a
//! request from an active PHP Console client, and the tests read the
//! messages it keeps and its state. The helper registration and the
//! default connector belong to the thread of the test.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/PHPConsoleHandlerTest.php

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_php_console_php_console::{
    CLIENT_INFO_COOKIE, Connector, DebugMessage, Dumper, Environment, ErrorMessage, Handler,
    Message, PHP_HEADERS_SIZE, SharedConnector, restore_exception_handler, set_exception_handler,
};
use php2rs_seldaek_monolog::error_handler::ErrorHandler;
use php2rs_seldaek_monolog::handler::{PhpConsoleHandler, PhpConsoleOptions};
use php2rs_seldaek_monolog::php_error::{self, E_ALL, E_USER_NOTICE, E_USER_WARNING};
use php2rs_seldaek_monolog::throwable::ThrowableObject;
use php2rs_seldaek_monolog::{Level, Logger, shared};
use rstest::{fixture, rstest};

/// A request from a PHP Console client.
#[derive(Debug, Default)]
struct ClientRequest {
    cookies: BTreeMap<String, String>,
    server: BTreeMap<String, String>,
    session: Mutex<PhpArray>,
}

impl Environment for ClientRequest {
    fn is_cli(&self) -> bool {
        false
    }

    fn cookie(&self, name: &str) -> Option<PhpString> {
        self.cookies.get(name).map(|value| value.as_str().into())
    }

    fn server(&self, name: &str) -> Option<PhpString> {
        self.server.get(name).map(|value| value.as_str().into())
    }

    fn post(&self) -> PhpArray {
        PhpArray::new()
    }

    fn set_cookie(&self, _name: &str, _value: &str, _path: &str) -> bool {
        true
    }

    fn headers_sent(&self) -> Option<(String, i64)> {
        None
    }

    fn header(&self, _line: &str) {}

    fn echo(&self, _bytes: &[u8]) {}

    fn session(&self) -> &Mutex<PhpArray> {
        &self.session
    }
}

struct Setup {
    connector: SharedConnector,
}

/// `setUp()`: a connector with an active client, from `10.0.0.1`.
#[fixture]
fn setup() -> Setup {
    let mut request = ClientRequest::default();
    request.cookies.insert(
        CLIENT_INFO_COOKIE.to_owned(),
        STANDARD.encode(b"{\"protocol\":5}"),
    );
    request
        .server
        .insert("REMOTE_ADDR".to_owned(), "10.0.0.1".to_owned());
    Setup {
        connector: Connector::new(Arc::new(request)).unwrap(),
    }
}

fn options(pairs: &[(&str, Value)]) -> PhpConsoleOptions {
    let mut array = PhpArray::new();
    for (name, value) in pairs {
        array.insert(*name, value.clone());
    }
    PhpConsoleOptions::from_array(&array).unwrap()
}

/// `initLogger($handlerOptions, $level)`.
fn init_logger(connector: &SharedConnector, options: PhpConsoleOptions) -> Logger {
    let logger = Logger::new("test");
    logger.push_handler(shared(
        PhpConsoleHandler::new(options, Some(connector.clone()), Level::Debug, true).unwrap(),
    ));
    logger
}

fn debug_messages(connector: &SharedConnector) -> Vec<DebugMessage> {
    connector
        .messages()
        .into_iter()
        .filter_map(|message| match message {
            Message::Debug(message) => Some(message),
            Message::Error(_) => None,
        })
        .collect()
}

fn error_messages(connector: &SharedConnector) -> Vec<ErrorMessage> {
    connector
        .messages()
        .into_iter()
        .filter_map(|message| match message {
            Message::Error(message) => Some(message),
            Message::Debug(_) => None,
        })
        .collect()
}

#[rstest]
fn testInitWithDefaultConnector() {
    let handler =
        PhpConsoleHandler::new(PhpConsoleOptions::default(), None, Level::Debug, true).unwrap();
    assert!(Arc::ptr_eq(
        &Connector::get_instance().unwrap(),
        &handler.get_connector()
    ));
}

#[rstest]
fn testInitWithCustomConnector(setup: Setup) {
    let handler = PhpConsoleHandler::new(
        PhpConsoleOptions::default(),
        Some(setup.connector.clone()),
        Level::Debug,
        true,
    )
    .unwrap();
    assert!(Arc::ptr_eq(&setup.connector, &handler.get_connector()));
}

#[rstest]
fn testDebug(setup: Setup) {
    init_logger(&setup.connector, PhpConsoleOptions::default())
        .add_record(Level::Debug, "test", PhpArray::new(), None)
        .unwrap();
    assert_eq!(
        debug_messages(&setup.connector)
            .iter()
            .map(|message| message.data.clone())
            .collect::<Vec<_>>(),
        vec![Value::from("test")]
    );
}

#[rstest]
fn testDebugContextInMessage(setup: Setup) {
    let mut context = PhpArray::new();
    context.insert(0, "tag".into());
    context.insert("custom", Value::Int(1_234_567));
    init_logger(&setup.connector, PhpConsoleOptions::default())
        .add_record(Level::Debug, "test", context, None)
        .unwrap();
    let message = &debug_messages(&setup.connector)[0];
    assert_eq!(
        (message.data.clone(), message.tags.clone()),
        (
            Value::from("test {\"custom\":1234567}"),
            Some(vec!["tag".to_owned()])
        )
    );
}

/// `testDebugTags($tagsContextKeys)`: each tags key gives the tags.
fn debug_tags(connector: &SharedConnector, tags_context_keys: Option<&[Key]>) {
    let expected_tags = Value::Int(7_654_321);
    let mut options = PhpConsoleOptions::default();
    if let Some(keys) = tags_context_keys {
        options.debug_tags_keys_in_context = keys.to_vec();
    }
    let keys = options.debug_tags_keys_in_context.clone();
    let logger = init_logger(connector, options);
    for key in &keys {
        let mut context = PhpArray::new();
        context.insert(key.clone(), expected_tags.clone());
        logger
            .add_record(Level::Debug, "test", context, None)
            .unwrap();
    }
    assert_eq!(
        debug_messages(connector)
            .into_iter()
            .map(|message| message.tags)
            .collect::<Vec<_>>(),
        vec![Some(vec!["7654321".to_owned()]); keys.len()]
    );
}

#[rstest]
fn testDebugTags(setup: Setup) {
    debug_tags(&setup.connector, None);
}

#[rstest]
fn testError(setup: Setup) {
    let code = E_USER_NOTICE;
    let line = i64::from(line!());
    let error_handler = ErrorHandler::register(
        Arc::new(init_logger(&setup.connector, PhpConsoleOptions::default())),
        None,
        None,
        Some(None),
    );
    error_handler.register_error_handler(BTreeMap::new(), false, E_USER_WARNING, true);
    error_handler
        .handle_error(code, "message", file!(), line)
        .unwrap();
    let message = &error_messages(&setup.connector)[0];
    assert_eq!(
        (
            message.code.clone(),
            message.data.clone(),
            message.file.as_deref(),
            message.line
        ),
        (
            Value::Int(code),
            Value::from("message"),
            Some(file!()),
            Some(line)
        )
    );
}

#[rstest]
fn testException(setup: Setup) {
    let exception = ThrowableObject::new(Thrown::new("Exception", "", 0)).at("/app/test.php", 10);
    let mut context = PhpArray::new();
    context.insert("exception", exception.object());
    init_logger(&setup.connector, PhpConsoleOptions::default())
        .add_record(
            Level::Error,
            "Uncaught Exception Exception: \"\" at /app/test.php line 10",
            context,
            None,
        )
        .unwrap();
    let message = &error_messages(&setup.connector)[0];
    assert_eq!(
        (
            message.class.as_str(),
            message.file.as_deref(),
            message.line
        ),
        ("Exception", Some("/app/test.php"), Some(10))
    );
}

#[rstest]
fn testWrongOptionsThrowsException() {
    let mut array = PhpArray::new();
    array.insert("xxx", Value::Int(1));
    let error = PhpConsoleOptions::from_array(&array).unwrap_err();
    assert_eq!(
        (error.class.as_str(), error.message.to_string_lossy()),
        ("RuntimeException", "Unknown options: xxx".into())
    );
}

#[rstest]
fn testOptionEnabled(setup: Setup) {
    init_logger(
        &setup.connector,
        options(&[("enabled", Value::Bool(false))]),
    )
    .add_record(Level::Debug, "test", PhpArray::new(), None)
    .unwrap();
    assert_eq!(debug_messages(&setup.connector).len(), 0);
}

#[rstest]
fn testOptionDebugTagsKeysInContext(setup: Setup) {
    debug_tags(
        &setup.connector,
        Some(&[Key::from("key1"), Key::from("key2")]),
    );
}

/// What each connector method leaves behind.
fn headers_limit_set(connector: &SharedConnector) -> bool {
    connector.headers_limit() == 2500 - PHP_HEADERS_SIZE
}

#[rstest]
#[case::sourcesBasePath(
    vec![("sourcesBasePath", Value::from(env!("CARGO_MANIFEST_DIR")))],
    |connector: &SharedConnector| connector.sources_base_path().is_some()
)]
#[case::serverEncoding(
    vec![("serverEncoding", Value::from("cp1251"))],
    |connector: &SharedConnector| connector.server_encoding() == "cp1251"
)]
#[case::password(
    vec![("password", Value::from("******"))],
    |connector: &SharedConnector| connector.set_password("other", true).is_err()
)]
#[case::enableSslOnlyMode(
    vec![("enableSslOnlyMode", Value::Bool(true))],
    |connector: &SharedConnector| connector.is_ssl_only_mode()
)]
#[case::ipMasks(
    vec![("ipMasks", Value::Array(PhpArray::list([Value::from("127.0.0.*")])))],
    |connector: &SharedConnector| !connector.is_active_client()
)]
#[case::headersLimit(vec![("headersLimit", Value::Int(2500))], headers_limit_set)]
#[case::enableEvalListener(
    vec![("enableEvalListener", Value::Bool(true)), ("password", Value::from("******"))],
    |connector: &SharedConnector| connector.is_eval_listener_started()
)]
fn testOptionCallsConnectorMethod(
    setup: Setup,
    #[case] option: Vec<(&str, Value)>,
    #[case] called: fn(&SharedConnector) -> bool,
) {
    PhpConsoleHandler::new(
        options(&option),
        Some(setup.connector.clone()),
        Level::Debug,
        true,
    )
    .unwrap();
    assert!(called(&setup.connector));
}

#[rstest]
fn testOptionDetectDumpTraceAndSource(setup: Setup) {
    PhpConsoleHandler::new(
        options(&[("detectDumpTraceAndSource", Value::Bool(true))]),
        Some(setup.connector.clone()),
        Level::Debug,
        true,
    )
    .unwrap();
    assert!(
        setup
            .connector
            .get_debug_dispatcher()
            .detect_trace_and_source()
    );
}

#[rstest]
#[case::dumperLevelLimit("dumperLevelLimit", Value::Int(1001), |dumper: &Dumper| Value::Int(dumper.level_limit))]
#[case::dumperItemsCountLimit("dumperItemsCountLimit", Value::Int(1002), |dumper: &Dumper| Value::Int(dumper.items_count_limit))]
#[case::dumperItemSizeLimit("dumperItemSizeLimit", Value::Int(1003), |dumper: &Dumper| Value::Int(dumper.item_size_limit))]
#[case::dumperDumpSizeLimit("dumperDumpSizeLimit", Value::Int(1004), |dumper: &Dumper| Value::Int(dumper.dump_size_limit))]
#[case::dumperDetectCallbacks("dumperDetectCallbacks", Value::Bool(true), |dumper: &Dumper| Value::Bool(dumper.detect_callbacks))]
fn testDumperOptions(
    setup: Setup,
    #[case] option: &str,
    #[case] value: Value,
    #[case] property: fn(&Dumper) -> Value,
) {
    PhpConsoleHandler::new(
        options(&[(option, value.clone())]),
        Some(setup.connector.clone()),
        Level::Debug,
        true,
    )
    .unwrap();
    let dumper = setup.connector.get_dumper();
    let dumper = dumper.lock().unwrap();
    assert_eq!(property(&dumper), value);
}

/// The installed handlers are known by what they do: they send the error
/// and the exception to the client.
#[rstest]
fn testOptionUseOwnErrorsAndExceptionsHandler(setup: Setup) {
    Handler::set_instance(Some(Handler::new(setup.connector.clone())));
    PhpConsoleHandler::new(
        options(&[
            ("useOwnErrorsHandler", Value::Bool(true)),
            ("useOwnExceptionsHandler", Value::Bool(true)),
        ]),
        Some(setup.connector.clone()),
        Level::Debug,
        true,
    )
    .unwrap();
    assert!(Handler::get_instance().unwrap().is_started());

    let errors_handler = php_error::set_error_handler(None, E_ALL).unwrap();
    assert!(errors_handler(E_USER_NOTICE, "text", "", 0).unwrap());
    let exceptions_handler = set_exception_handler(None).unwrap();
    exceptions_handler(&ThrowableObject::new(Thrown::new("Exception", "thrown", 0)).object())
        .unwrap();
    let messages: Vec<Value> = setup
        .connector
        .messages()
        .into_iter()
        .map(|message| match message {
            Message::Error(message) => message.data,
            Message::Debug(message) => message.data,
        })
        .collect();
    assert_eq!(messages, ["text".into(), "thrown".into()]);

    restore_exception_handler();
    php_error::restore_error_handler();
    restore_exception_handler();
    php_error::restore_error_handler();
    Handler::set_instance(None);
}
