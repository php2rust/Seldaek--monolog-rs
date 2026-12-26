//! PsrLoggerTest.php at php-console/php-console 3.1.8. The mocked
//! connector is a connector with an active client; the test reads the
//! messages it keeps.
//!
//! Upstream: php-console/php-console test/Test/PsrLoggerTest.php

use std::error::Error;
use std::sync::Arc;

use php2rs_compatibility_tools::value::ops::to_string;
use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_php_console_php_console::dispatcher::IgnoreTraceCalls;
use php2rs_php_console_php_console::{Message, PsrLogger, SharedConnector};
use php2rs_php_fig_log::{ContextValue, LogLevel, LoggerInterface};
use rstest::{fixture, rstest};

use crate::support::active_connector;

/// `setUp()`.
#[fixture]
fn connector() -> SharedConnector {
    active_connector()
}

/// `getLogger()`.
fn get_logger(connector: &SharedConnector) -> PsrLogger {
    PsrLogger::new(Some(connector.clone()), None, IgnoreTraceCalls::Number(1)).unwrap()
}

/// `getLogs()`: `level message` lines.
fn get_logs(connector: &SharedConnector) -> Vec<String> {
    connector
        .messages()
        .into_iter()
        .map(|message| match message {
            Message::Error(message) => format!(
                "{} {}",
                message
                    .class
                    .trim_start_matches("PSR_")
                    .to_ascii_lowercase(),
                to_string(&message.data)
                    .unwrap_or_default()
                    .to_string_lossy()
            ),
            Message::Debug(message) => format!(
                "{} {}",
                message
                    .tags
                    .unwrap_or_default()
                    .first()
                    .cloned()
                    .unwrap_or_default(),
                to_string(&message.data)
                    .unwrap_or_default()
                    .to_string_lossy()
            ),
        })
        .collect()
}

#[rstest]
fn testContextDataIsDumped(connector: SharedConnector) {
    let dumper = connector.get_dumper().lock().unwrap().clone();
    let string = "x".repeat(usize::try_from(dumper.item_size_limit + 1).unwrap());
    get_logger(&connector).log(
        LogLevel::Info,
        "{var}",
        vec![("var".to_owned(), ContextValue::from(string.as_str()))],
    );
    let dumped = to_string(&dumper.dump(&string.as_str().into())).unwrap();
    assert_eq!(
        get_logs(&connector)[0],
        format!("info {}", dumped.to_string_lossy())
    );
}

#[rstest]
fn testExceptionContextVarIsDispatched(connector: SharedConnector) {
    let exception: Arc<dyn Error + Send + Sync> =
        Arc::new(Thrown::new("Exception", "exception message", 0));
    get_logger(&connector).log(
        LogLevel::Critical,
        "error",
        vec![("exception".to_owned(), ContextValue::Exception(exception))],
    );
    let messages = connector.messages();
    assert_eq!(
        (
            messages.len(),
            matches!(&messages[0], Message::Error(message) if message.data == Value::from("exception message"))
        ),
        (1, true)
    );
}
