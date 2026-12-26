//! Formatters: what a handler makes of a record before it writes it.
//!
//! Formatters are configured with `&mut self` methods before they are
//! shared ([`crate::SharedFormatter`]); a shared formatter does not
//! change. PHP's fluent setters (`return $this`) are builder methods here.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/FormatterInterface.php src/Monolog/Formatter/WrappingFormatterInterface.php

mod chrome_php_formatter;
mod elastica_formatter;
mod elasticsearch_formatter;
mod flowdock_formatter;
mod fluentd_formatter;
mod gelf_message_formatter;
mod google_cloud_logging_formatter;
mod html_formatter;
mod json_formatter;
mod json_subclass;
mod line_formatter;
mod loggly_formatter;
mod logmatic_formatter;
mod logstash_formatter;
mod mongodb_formatter;
pub(crate) mod normalizer_formatter;
mod redacting_formatter;
mod scalar_formatter;
mod syslog_formatter;
mod wildfire_formatter;

use std::any::Any;

use php2rs_compatibility_tools::value::{Thrown, Value};

pub use self::chrome_php_formatter::ChromePHPFormatter;
pub use self::elastica_formatter::{ElasticaDocument, ElasticaFormatter};
pub use self::elasticsearch_formatter::ElasticsearchFormatter;
pub use self::flowdock_formatter::FlowdockFormatter;
pub use self::fluentd_formatter::FluentdFormatter;
pub use self::gelf_message_formatter::{GelfMessage, GelfMessageFormatter};
pub use self::google_cloud_logging_formatter::GoogleCloudLoggingFormatter;
pub use self::html_formatter::HtmlFormatter;
pub use self::json_formatter::{BatchMode, JsonFormatter};
pub use self::line_formatter::{LineFormatter, StacktracesParser};
pub use self::loggly_formatter::LogglyFormatter;
pub use self::logmatic_formatter::LogmaticFormatter;
pub use self::logstash_formatter::LogstashFormatter;
pub use self::mongodb_formatter::{BsonObject, MongoDBFormatter};
pub use self::normalizer_formatter::NormalizerFormatter;
pub use self::redacting_formatter::{RedactingFormatter, RedactingOptions};
pub use self::scalar_formatter::ScalarFormatter;
pub use self::syslog_formatter::SyslogFormatter;
pub use self::wildfire_formatter::WildfireFormatter;
use crate::{LogRecord, SharedFormatter};

/// Formats records (`FormatterInterface`).
pub trait FormatterInterface: Send + Sync {
    /// `format($record)`: the formatted record, a string for most
    /// formatters.
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown>;

    /// `formatBatch($records)`: the formatted records.
    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown>;

    /// `WrappingFormatterInterface::getWrappedFormatter()`: the formatter
    /// this one delegates the actual formatting to; `None` for a
    /// formatter that wraps none.
    fn get_wrapped_formatter(&self) -> Option<SharedFormatter> {
        None
    }

    /// The formatter as [`Any`], for PHP's `instanceof` checks on a
    /// formatter class; `None` for a formatter that no check names.
    fn as_any(&self) -> Option<&dyn Any> {
        None
    }
}
