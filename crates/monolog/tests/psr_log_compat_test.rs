//! PsrLogCompatTest.php at monolog/monolog e371dd28.
//!
//! Not ported: `testThrowsOnInvalidLevel` and `testObjectCastToString`.
//! php2rs-php-fig-log's Rust `LogLevel` is an enum and a message is a `&str`, so an
//! invalid level or a `Stringable` message cannot reach the logger.
//!
//! Upstream: monolog/monolog tests/Monolog/PsrLogCompatTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::value::object::StringableObject;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, ops, stream};
use php2rs_php_fig_log::{ContextValue, LogLevel, LoggerInterface, context};
use php2rs_seldaek_monolog::formatter::LineFormatter;
use php2rs_seldaek_monolog::handler::{FormattableHandlerInterface, TestHandler};
use php2rs_seldaek_monolog::processor::PsrLogMessageProcessor;
use php2rs_seldaek_monolog::{JsonSerializableDateTimeImmutable, Logger};
use rstest::rstest;

/// `getLogger()` and the handler that `getLogs()` reads.
fn get_logger() -> (Logger, Arc<TestHandler>) {
    let logger = Logger::new("foo");
    let handler = Arc::new(TestHandler::default());
    logger.push_handler(handler.clone());
    logger.push_processor(Arc::new(PsrLogMessageProcessor::new(None, false)));
    handler
        .set_formatter(Arc::new(LineFormatter::new(
            Some("%level_name% %message%"),
            None,
        )))
        .unwrap();
    (logger, handler)
}

/// `getLogs()`: the formatted records, with the level name in lower
/// case.
fn get_logs(handler: &TestHandler) -> Vec<String> {
    handler
        .get_records()
        .iter()
        .map(|record| {
            let formatted = ops::to_string(&record.formatted).unwrap().to_string();
            let upper = formatted.bytes().take_while(u8::is_ascii_uppercase).count();
            format!(
                "{}{}",
                formatted[..upper].to_ascii_lowercase(),
                &formatted[upper..]
            )
        })
        .collect()
}

/// `createStringable($string)`.
fn create_stringable(string: &str) -> Value {
    StringableObject::object("Stringable", string)
}

#[test]
fn testImplements() {
    let (logger, _) = get_logger();
    let logger: &dyn LoggerInterface = &logger;
    logger.debug("implements", Vec::new());
}

#[rstest]
#[case::emergency(LogLevel::Emergency, "message of level emergency with context: {user}")]
#[case::alert(LogLevel::Alert, "message of level alert with context: {user}")]
#[case::critical(LogLevel::Critical, "message of level critical with context: {user}")]
#[case::error(LogLevel::Error, "message of level error with context: {user}")]
#[case::warning(LogLevel::Warning, "message of level warning with context: {user}")]
#[case::notice(LogLevel::Notice, "message of level notice with context: {user}")]
#[case::info(LogLevel::Info, "message of level info with context: {user}")]
#[case::debug(LogLevel::Debug, "message of level debug with context: {user}")]
fn testLogsAtAllLevels(#[case] level: LogLevel, #[case] message: &str) {
    let (logger, handler) = get_logger();
    let user = || context([("user", "Bob")]);
    match level {
        LogLevel::Emergency => logger.emergency(message, user()),
        LogLevel::Alert => logger.alert(message, user()),
        LogLevel::Critical => logger.critical(message, user()),
        LogLevel::Error => logger.error(message, user()),
        LogLevel::Warning => logger.warning(message, user()),
        LogLevel::Notice => logger.notice(message, user()),
        LogLevel::Info => logger.info(message, user()),
        LogLevel::Debug => logger.debug(message, user()),
    }
    logger.log(level, message, user());
    let level = level.as_str();
    let expected = vec![
        format!("{level} message of level {level} with context: Bob"),
        format!("{level} message of level {level} with context: Bob"),
    ];
    assert_eq!(expected, get_logs(&handler));
}

#[test]
fn testContextReplacement() {
    let (logger, handler) = get_logger();
    logger.info(
        "{Message {nothing} {user} {foo.bar} a}",
        context([("user", "Bob"), ("foo.bar", "Bar")]),
    );
    assert_eq!(
        vec!["info {Message {nothing} Bob Bar a}".to_owned()],
        get_logs(&handler)
    );
}

#[test]
fn testContextCanContainAnything() {
    let closed = stream::fopen(b"php://memory", b"r").unwrap().unwrap();
    stream::fclose(&closed).unwrap();
    let mut nested = PhpArray::new();
    nested.insert("with object", create_stringable(""));
    let context = vec![
        ("bool".to_owned(), ContextValue::Value(true.into())),
        ("null".to_owned(), ContextValue::Value(Value::Null)),
        ("string".to_owned(), "Foo".into()),
        ("int".to_owned(), ContextValue::Value(0.into())),
        ("float".to_owned(), ContextValue::Value(0.5.into())),
        (
            "nested".to_owned(),
            ContextValue::Value(Value::Array(nested)),
        ),
        (
            "object".to_owned(),
            ContextValue::Value(
                JsonSerializableDateTimeImmutable::new(
                    true,
                    Some(&DateTimeZone::new("Europe/London").unwrap()),
                )
                .object(),
            ),
        ),
        (
            "resource".to_owned(),
            ContextValue::Value(Value::Resource(
                stream::fopen(b"php://memory", b"r").unwrap().unwrap(),
            )),
        ),
        (
            "closed".to_owned(),
            ContextValue::Value(Value::Resource(closed)),
        ),
    ];
    let (logger, handler) = get_logger();
    logger.warning("Crazy context data", context);
    assert_eq!(
        vec!["warning Crazy context data".to_owned()],
        get_logs(&handler)
    );
}

#[test]
fn testContextExceptionKeyCanBeExceptionOrOtherValues() {
    let (logger, handler) = get_logger();
    logger.warning("Random message", context([("exception", "oops")]));
    logger.critical(
        "Uncaught Exception!",
        vec![(
            "exception".to_owned(),
            ContextValue::Exception(Arc::new(Thrown::new("LogicException", "Fail", 0))),
        )],
    );
    assert_eq!(
        vec![
            "warning Random message".to_owned(),
            "critical Uncaught Exception!".to_owned()
        ],
        get_logs(&handler)
    );
}
