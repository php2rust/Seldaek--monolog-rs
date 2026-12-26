//! Handlers: where records go. A logger passes each record to its
//! handlers in turn until one of them stops the bubbling.
//!
//! Handlers are shared ([`crate::SharedHandler`]) and keep their state
//! behind locks, so every method takes `&self`, as PHP's methods change
//! the object in place.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/HandlerInterface.php src/Monolog/Handler/Handler.php src/Monolog/Handler/ProcessableHandlerInterface.php src/Monolog/Handler/FormattableHandlerInterface.php

mod abstract_handler;
mod abstract_processing_handler;
pub mod abstract_syslog_handler;
mod amqp_handler;
mod browser_console_handler;
mod buffer_handler;
mod chrome_php_handler;
mod couch_db_handler;
mod cube_handler;
pub mod curl;
mod deduplication_handler;
mod doctrine_couch_db_handler;
mod dynamo_db_handler;
pub mod elastic_http;
mod elastica_handler;
mod elasticsearch_handler;
mod error_log_handler;
mod filter_handler;
pub mod fingers_crossed;
mod fingers_crossed_handler;
mod fire_php_handler;
mod fleep_hook_handler;
mod flowdock_handler;
mod frankenphp_handler;
mod gelf_handler;
mod group_handler;
mod handler_wrapper;
mod ifttt_handler;
mod insight_ops_handler;
mod log_entries_handler;
mod log_monster_handler;
mod loggly_handler;
mod logmatic_handler;
pub mod mail_handler;
mod mandrill_handler;
pub mod missing_extension_exception;
mod mongodb_handler;
mod native_mailer_handler;
mod nested;
mod new_relic_handler;
mod noop_handler;
mod null_handler;
mod overflow_handler;
mod php_console_handler;
mod process_handler;
mod psr_handler;
mod pushover_handler;
mod redis_handler;
mod redis_pub_sub_handler;
mod rollbar_api_logger;
mod rollbar_handler;
mod rotating_file_handler;
mod sampling_handler;
mod send_grid_handler;
pub mod slack;
mod slack_handler;
mod slack_webhook_handler;
pub mod socket;
pub(crate) mod socket_handler;
mod sqs_handler;
mod stream_handler;
mod symfony_mailer_handler;
pub mod syslog_handler;
pub mod syslog_udp;
mod syslog_udp_handler;
mod telegram_bot_handler;
mod test_handler;
pub mod web_request;
mod zend_monitor_handler;

use std::any;

use php2rs_compatibility_tools::value::Thrown;
pub use php2rs_graylog2_gelf_php::amqp::AmqpExchange;

pub use self::abstract_handler::AbstractHandler;
pub use self::abstract_processing_handler::{AbstractProcessingHandler, handle_processing};
pub use self::amqp_handler::{AmqpChannel, AmqpHandler, AmqpMessage, AmqpTarget};
pub use self::browser_console_handler::BrowserConsoleHandler;
pub use self::buffer_handler::{BufferHandler, BufferHandlerOptions};
pub use self::chrome_php_handler::ChromePHPHandler;
pub use self::couch_db_handler::{CouchDBHandler, CouchDBOptions};
pub use self::cube_handler::CubeHandler;
pub use self::deduplication_handler::{DeduplicationHandler, DeduplicationOptions};
pub use self::doctrine_couch_db_handler::{
    CouchDBClient, CouchDBHttpClient, DoctrineCouchDBHandler,
};
#[cfg(feature = "dynamodb")]
pub use self::dynamo_db_handler::AwsDynamoDbClient;
pub use self::dynamo_db_handler::{AttributeValue, DynamoDbClient, DynamoDbHandler, Item};
pub use self::elastica_handler::{ElasticaClient, ElasticaHandler, ElasticaOptions};
pub use self::elasticsearch_handler::{
    ElasticsearchClient, ElasticsearchHandler, ElasticsearchOptions, OpType,
};
pub use self::error_log_handler::{ErrorLogHandler, ErrorLogWriter};
pub use self::filter_handler::{AcceptedLevels, FilterHandler};
pub use self::fingers_crossed_handler::{
    Activation, FingersCrossedHandler, FingersCrossedOptions, SharedActivationStrategy,
};
pub use self::fire_php_handler::FirePHPHandler;
pub use self::fleep_hook_handler::FleepHookHandler;
pub use self::flowdock_handler::FlowdockHandler;
pub use self::frankenphp_handler::{
    FRANKENPHP_LOG_LEVEL_DEBUG, FRANKENPHP_LOG_LEVEL_ERROR, FRANKENPHP_LOG_LEVEL_INFO,
    FRANKENPHP_LOG_LEVEL_WARN, FrankenPhpHandler, FrankenPhpLog,
};
pub use self::gelf_handler::GelfHandler;
pub use self::group_handler::{FallbackGroupHandler, GroupHandler, WhatFailureGroupHandler};
pub use self::handler_wrapper::HandlerWrapper;
pub use self::ifttt_handler::IftttHandler;
pub use self::insight_ops_handler::InsightOpsHandler;
pub use self::log_entries_handler::LogEntriesHandler;
pub use self::log_monster_handler::LogMonsterHandler;
pub use self::loggly_handler::{LogglyHandler, LogglyTag};
pub use self::logmatic_handler::LogmaticHandler;
pub use self::mandrill_handler::{MandrillHandler, MandrillMessage};
pub use self::mongodb_handler::{MongoDBClient, MongoDBCollection, MongoDBHandler};
pub use self::native_mailer_handler::{MailFunction, NativeMailerHandler};
pub use self::nested::{HandlerFactory, Nested};
pub use self::new_relic_handler::{NewRelicAgent, NewRelicHandler, NewRelicOptions};
pub use self::noop_handler::NoopHandler;
pub use self::null_handler::NullHandler;
pub use self::overflow_handler::OverflowHandler;
pub use self::php_console_handler::{PhpConsoleHandler, PhpConsoleOptions};
pub use self::process_handler::ProcessHandler;
pub use self::psr_handler::{PsrHandler, SharedLogger};
pub use self::pushover_handler::{PushoverHandler, PushoverOptions};
pub use self::redis_handler::{RedisConnection, RedisHandler};
pub use self::redis_pub_sub_handler::RedisPubSubHandler;
pub use self::rollbar_api_logger::{
    DEFAULT_ENDPOINT as ROLLBAR_DEFAULT_ENDPOINT, RollbarApiLogger, RollbarConfig,
};
pub use self::rollbar_handler::{RollbarHandler, RollbarLogger};
pub use self::rotating_file_handler::{GlobPattern, RotatingFileHandler, RotatingFileOptions};
pub use self::sampling_handler::SamplingHandler;
pub use self::send_grid_handler::{SendGridHandler, SendGridOptions};
pub use self::slack_handler::{SlackHandler, SlackOptions};
pub use self::slack_webhook_handler::SlackWebhookHandler;
pub use self::socket_handler::{SocketHandler, SocketHandlerOptions};
#[cfg(feature = "sqs")]
pub use self::sqs_handler::AwsSqsClient;
pub use self::sqs_handler::{SqsClient, SqsHandler};
pub use self::stream_handler::{Stream, StreamHandler, StreamHandlerOptions, StreamWrite};
pub use self::symfony_mailer_handler::{
    Email, EmailBody, EmailCallback, EmailTemplate, LettreMailer, MailerInterface, SharedMailer,
    SymfonyMailerHandler,
};
pub use self::syslog_handler::SyslogHandler;
pub use self::syslog_udp_handler::{SharedSyslogSocket, SyslogUdpHandler, SyslogUdpOptions};
pub use self::telegram_bot_handler::{TelegramBotHandler, TelegramBotOptions};
pub use self::test_handler::{RecordAssertions, TestHandler};
pub use self::zend_monitor_handler::{ZendMonitor, ZendMonitorHandler, ZendMonitorSeverity};
use crate::{LogRecord, SharedFormatter, SharedProcessor};

/// A handler (`HandlerInterface`), with the defaults of the abstract
/// `Handler` class.
pub trait HandlerInterface: Send + Sync {
    /// `isHandling($record)`: whether `handle()` would take the record.
    /// Only the level is set on a record this is asked about, as
    /// `Logger::isHandling()` builds it before processors run.
    fn is_handling(&self, record: &LogRecord) -> bool;

    /// `handle($record)`: true stops the bubbling to the next handler.
    fn handle(&self, record: LogRecord) -> Result<bool, Thrown>;

    /// `handleBatch($records)`: each record through `handle()`.
    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        for record in records {
            self.handle(record)?;
        }
        Ok(())
    }

    /// `close()`: frees the handler's resources. It may be opened again
    /// by the next `handle()`.
    fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    /// `reset()`, for a handler that implements `ResettableInterface`;
    /// by default nothing happens.
    fn reset(&self) {}

    /// `get_class($handler)`, for error messages: `Monolog\Handler\Name`
    /// for this crate's handlers, else the Rust type name.
    fn class(&self) -> String {
        php_class_name(any::type_name_of_val(self))
    }

    /// The handler as a `ProcessableHandlerInterface`, if it is one.
    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        None
    }

    /// The handler as a `FormattableHandlerInterface`, if it is one.
    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        None
    }
}

/// A handler that runs processors (`ProcessableHandlerInterface`).
pub trait ProcessableHandlerInterface {
    /// `pushProcessor($callback)`: adds a processor at the top of the
    /// stack.
    fn push_processor(&self, processor: SharedProcessor);

    /// `popProcessor()`: removes the processor at the top of the stack.
    /// An empty stack is a `LogicException`.
    fn pop_processor(&self) -> Result<SharedProcessor, Thrown>;
}

/// A handler that formats records (`FormattableHandlerInterface`).
pub trait FormattableHandlerInterface {
    /// `setFormatter($formatter)`. A handler that passes the formatter to
    /// a nested handler fails when that handler takes none.
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown>;

    /// `getFormatter()`: the formatter, the default one if none was set.
    fn get_formatter(&self) -> Result<SharedFormatter, Thrown>;
}

/// The PHP class of a handler from its Rust type name.
fn php_class_name(rust: &str) -> String {
    rust.strip_prefix(concat!(env!("CARGO_CRATE_NAME"), "::handler::"))
        .and_then(|path| path.rsplit("::").next())
        .map_or_else(
            || rust.to_owned(),
            |name| format!("Monolog\\Handler\\{name}"),
        )
}

/// The `UnexpectedValueException` of a wrapper whose nested handler takes
/// no formatter.
fn no_formatter(handler: &dyn HandlerInterface) -> Thrown {
    Thrown::new(
        "UnexpectedValueException",
        format!(
            "The nested handler of type {} does not support formatters.",
            handler.class()
        ),
        0,
    )
}
