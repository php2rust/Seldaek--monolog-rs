//! `PHPConsoleHandler`: sends records to the Google Chrome extension
//! "PHP Console" through the php-console library.
//!
//! The library is the `php2rs-php-console-php-console` crate. The options array is
//! [`PhpConsoleOptions`]; [`PhpConsoleOptions::from_array`] takes PHP's
//! array and refuses unknown names as PHP's constructor does. The
//! `useOwnErrorsHandler` and `useOwnExceptionsHandler` options start
//! `PhpConsole\Handler`, for the errors and exceptions of the thread.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/PHPConsoleHandler.php

use std::fmt;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, ops};
use php2rs_php_console_php_console::dispatcher::IgnoreTraceCalls;
use php2rs_php_console_php_console::storage::SharedStorage;
use php2rs_php_console_php_console::{
    Connector, Handler as VendorPhpConsoleHandler, Helper, SharedConnector,
};

use super::AbstractHandler;
use super::abstract_processing_handler::{
    AbstractProcessingHandler, handle_processing, processing_handler,
};
use crate::formatter::LineFormatter;
use crate::shared::lock;
use crate::throwable::ThrowableObject;
use crate::utils::json_encode;
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, shared};

/// The option names, in the order of PHP's `$options` property.
const OPTION_NAMES: [&str; 21] = [
    "enabled",
    "classesPartialsTraceIgnore",
    "debugTagsKeysInContext",
    "useOwnErrorsHandler",
    "useOwnExceptionsHandler",
    "sourcesBasePath",
    "registerHelper",
    "serverEncoding",
    "headersLimit",
    "password",
    "enableSslOnlyMode",
    "ipMasks",
    "enableEvalListener",
    "dumperDetectCallbacks",
    "dumperLevelLimit",
    "dumperItemsCountLimit",
    "dumperItemSizeLimit",
    "dumperDumpSizeLimit",
    "detectDumpTraceAndSource",
    "dataStorage",
    // Not an option: keeps the array a fixed size for the check below.
    "",
];

/// The handler's options (PHP's `$options` array).
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the flags are the PHP options array's boolean entries"
)]
pub struct PhpConsoleOptions {
    /// `enabled`: is PHP Console server enabled.
    pub enabled: bool,
    /// `classesPartialsTraceIgnore`: hide calls of classes started with...
    pub classes_partials_trace_ignore: Vec<String>,
    /// `debugTagsKeysInContext`: the context keys that hold debug tags.
    pub debug_tags_keys_in_context: Vec<Key>,
    /// `useOwnErrorsHandler`: enable errors handling.
    pub use_own_errors_handler: bool,
    /// `useOwnExceptionsHandler`: enable exceptions handling.
    pub use_own_exceptions_handler: bool,
    /// `sourcesBasePath`: base path of all project sources to strip in
    /// errors source paths.
    pub sources_base_path: Option<String>,
    /// `registerHelper`: register `PhpConsole\Helper` that allows short
    /// debug calls.
    pub register_helper: bool,
    /// `serverEncoding`: server internal encoding.
    pub server_encoding: Option<String>,
    /// `headersLimit`: set headers size limit for your web-server.
    pub headers_limit: Option<i64>,
    /// `password`: protect PHP Console connection by password.
    pub password: Option<String>,
    /// `enableSslOnlyMode`: force connection by SSL for clients with PHP
    /// Console installed.
    pub enable_ssl_only_mode: bool,
    /// `ipMasks`: set IP masks of clients that will be allowed to connect
    /// to PHP Console.
    pub ip_masks: Vec<String>,
    /// `enableEvalListener`: enable eval request to be handled by eval
    /// dispatcher (if enabled, `password` option is also required).
    pub enable_eval_listener: bool,
    /// `dumperDetectCallbacks`: convert callback items in dumper vars to
    /// `(callback SomeClass::someMethod)` strings.
    pub dumper_detect_callbacks: bool,
    /// `dumperLevelLimit`: maximum dumped vars array or object nested dump
    /// level.
    pub dumper_level_limit: i64,
    /// `dumperItemsCountLimit`: maximum dumped var same level array items
    /// or object properties number.
    pub dumper_items_count_limit: i64,
    /// `dumperItemSizeLimit`: maximum length of any string or dumped array
    /// item.
    pub dumper_item_size_limit: i64,
    /// `dumperDumpSizeLimit`: maximum approximate size of dumped vars
    /// result formatted in JSON.
    pub dumper_dump_size_limit: i64,
    /// `detectDumpTraceAndSource`: autodetect and append trace data to
    /// debug.
    pub detect_dump_trace_and_source: bool,
    /// `dataStorage`: fixes problem with custom `$_SESSION` handler.
    pub data_storage: Option<SharedStorage>,
}

impl Default for PhpConsoleOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            classes_partials_trace_ignore: vec!["Monolog\\".to_owned()],
            debug_tags_keys_in_context: vec![Key::Int(0), Key::from("tag")],
            use_own_errors_handler: false,
            use_own_exceptions_handler: false,
            sources_base_path: None,
            register_helper: true,
            server_encoding: None,
            headers_limit: None,
            password: None,
            enable_ssl_only_mode: false,
            ip_masks: Vec::new(),
            enable_eval_listener: false,
            dumper_detect_callbacks: false,
            dumper_level_limit: 5,
            dumper_items_count_limit: 100,
            dumper_item_size_limit: 5000,
            dumper_dump_size_limit: 500_000,
            detect_dump_trace_and_source: false,
            data_storage: None,
        }
    }
}

impl PhpConsoleOptions {
    /// `initOptions($options)`: the defaults with PHP's options array
    /// over them. A name that is not an option is a `RuntimeException`.
    /// A `dataStorage` value is not a Rust storage, so it is ignored, as
    /// PHP ignores a value that is not a `PhpConsole\Storage`.
    pub fn from_array(options: &PhpArray) -> Result<Self, Thrown> {
        let wrong_options: Vec<String> = options
            .keys()
            .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
            .filter(|name| name.is_empty() || !OPTION_NAMES.contains(&name.as_str()))
            .collect();
        if !wrong_options.is_empty() {
            return Err(Thrown::new(
                "RuntimeException",
                format!("Unknown options: {}", wrong_options.join(", ")),
                0,
            ));
        }
        let mut result = Self::default();
        for (key, value) in options.iter() {
            let name = String::from_utf8_lossy(&key.bytes()).into_owned();
            result.set(&name, value);
        }
        Ok(result)
    }

    /// Sets the option `name` from a PHP value.
    fn set(&mut self, name: &str, value: &Value) {
        match name {
            "enabled" => self.enabled = value.is_truthy(),
            "classesPartialsTraceIgnore" => self.classes_partials_trace_ignore = strings(value),
            "debugTagsKeysInContext" => {
                self.debug_tags_keys_in_context = match value {
                    Value::Array(keys) => keys.values().filter_map(Key::from_value).collect(),
                    _ => Vec::new(),
                };
            }
            "useOwnErrorsHandler" => self.use_own_errors_handler = value.is_truthy(),
            "useOwnExceptionsHandler" => self.use_own_exceptions_handler = value.is_truthy(),
            "sourcesBasePath" => self.sources_base_path = optional_string(value),
            "registerHelper" => self.register_helper = value.is_truthy(),
            "serverEncoding" => self.server_encoding = optional_string(value),
            "headersLimit" => {
                self.headers_limit = (!matches!(value, Value::Null)).then(|| ops::to_int(value));
            }
            "password" => self.password = optional_string(value),
            "enableSslOnlyMode" => self.enable_ssl_only_mode = value.is_truthy(),
            "ipMasks" => self.ip_masks = strings(value),
            "enableEvalListener" => self.enable_eval_listener = value.is_truthy(),
            "dumperDetectCallbacks" => self.dumper_detect_callbacks = value.is_truthy(),
            "dumperLevelLimit" => self.dumper_level_limit = ops::to_int(value),
            "dumperItemsCountLimit" => self.dumper_items_count_limit = ops::to_int(value),
            "dumperItemSizeLimit" => self.dumper_item_size_limit = ops::to_int(value),
            "dumperDumpSizeLimit" => self.dumper_dump_size_limit = ops::to_int(value),
            "detectDumpTraceAndSource" => self.detect_dump_trace_and_source = value.is_truthy(),
            _ => {}
        }
    }
}

/// `(string) $value`, or `None` for null.
fn optional_string(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        other => Some(
            ops::to_string(other)
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        ),
    }
}

/// The strings of an array.
fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items.values().filter_map(optional_string).collect(),
        _ => Vec::new(),
    }
}

/// `array_shift($array)`: the first element removed, and integer keys
/// numbered again from 0.
fn array_shift(array: &PhpArray) -> PhpArray {
    let mut shifted = PhpArray::new();
    let mut next = 0;
    for (key, value) in array.iter().skip(1) {
        match key {
            Key::Int(_) => {
                shifted.insert(next, value.clone());
                next += 1;
            }
            Key::Str(_) => shifted.insert(key.clone(), value.clone()),
        }
    }
    shifted
}

/// `PHPConsoleHandler`: sends records to the Google Chrome extension "PHP
/// Console" through the php-console library.
pub struct PhpConsoleHandler {
    base: AbstractHandler,
    options: PhpConsoleOptions,
    connector: SharedConnector,
}

impl fmt::Debug for PhpConsoleHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PhpConsoleHandler")
            .field("base", &self.base)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl PhpConsoleHandler {
    /// `new PHPConsoleHandler($options, $connector, $level, $bubble)`:
    /// without a connector, `Connector::getInstance()`.
    pub fn new(
        options: PhpConsoleOptions,
        connector: Option<SharedConnector>,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        let base = AbstractHandler::new(level, bubble)?;
        let connector = Self::init_connector(&options, connector)?;
        Ok(Self {
            base,
            options,
            connector,
        })
    }

    /// `initConnector($connector)`.
    fn init_connector(
        options: &PhpConsoleOptions,
        connector: Option<SharedConnector>,
    ) -> Result<SharedConnector, Thrown> {
        let connector = if let Some(connector) = connector {
            connector
        } else {
            if let Some(storage) = &options.data_storage {
                Connector::set_postpone_storage(storage.clone())?;
            }
            Connector::get_instance()?
        };

        if options.register_helper && !Helper::is_registered() {
            Helper::register(None, None)?;
        }

        if options.enabled && connector.is_active_client() {
            if options.use_own_errors_handler || options.use_own_exceptions_handler {
                let handler = VendorPhpConsoleHandler::get_instance()?;
                handler.set_handle_errors(options.use_own_errors_handler)?;
                handler.set_handle_exceptions(options.use_own_exceptions_handler)?;
                handler.start()?;
            }
            if let Some(sources_base_path) = &options.sources_base_path {
                connector.set_sources_base_path(sources_base_path)?;
            }
            if let Some(server_encoding) = &options.server_encoding {
                connector.set_server_encoding(server_encoding);
            }
            if let Some(password) = &options.password {
                connector.set_password(password, true)?;
            }
            if options.enable_ssl_only_mode {
                connector.enable_ssl_only_mode();
            }
            if !options.ip_masks.is_empty() {
                let ip_masks: Vec<&str> = options.ip_masks.iter().map(String::as_str).collect();
                connector.set_allowed_ip_masks(&ip_masks);
            }
            if let Some(headers_limit) = options.headers_limit
                && headers_limit > 0
            {
                connector.set_headers_limit(headers_limit)?;
            }
            if options.detect_dump_trace_and_source {
                connector
                    .get_debug_dispatcher()
                    .set_detect_trace_and_source(true);
            }
            {
                let dumper = connector.get_dumper();
                let mut dumper = lock(&dumper);
                dumper.level_limit = options.dumper_level_limit;
                dumper.items_count_limit = options.dumper_items_count_limit;
                dumper.item_size_limit = options.dumper_item_size_limit;
                dumper.dump_size_limit = options.dumper_dump_size_limit;
                dumper.detect_callbacks = options.dumper_detect_callbacks;
            }
            if options.enable_eval_listener {
                connector.start_eval_requests_listener()?;
            }
        }

        Ok(connector)
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `getConnector()`.
    pub fn get_connector(&self) -> SharedConnector {
        self.connector.clone()
    }

    /// `getOptions()`.
    pub const fn get_options(&self) -> &PhpConsoleOptions {
        &self.options
    }

    /// `handle($record)`: a record goes to the console only when it is
    /// enabled and the client is active.
    fn handle_record(&self, record: LogRecord) -> Result<bool, Thrown> {
        if self.options.enabled && self.connector.is_active_client() {
            return handle_processing(self, record);
        }
        Ok(!self.base.get_bubble())
    }

    /// `$this->options['classesPartialsTraceIgnore']`.
    fn ignore_trace_calls(&self) -> IgnoreTraceCalls {
        IgnoreTraceCalls::ClassPrefixes(self.options.classes_partials_trace_ignore.clone())
    }

    /// `handleDebugRecord($record)`.
    fn handle_debug_record(&self, record: &LogRecord) -> Result<(), Thrown> {
        let (tags, filtered_context) = self.get_record_tags(record);
        let mut message = record.message.clone();
        if !filtered_context.is_empty() {
            let mut non_empty = PhpArray::new();
            for (key, value) in filtered_context.iter() {
                if value.is_truthy() {
                    non_empty.insert(key.clone(), value.clone());
                }
            }
            let dumper = self.connector.get_dumper();
            let dump = lock(&dumper).dump(&Value::Array(non_empty));
            message.push(' ');
            message.push_str(&json_encode(&dump, None, true)?);
        }
        self.connector.get_debug_dispatcher().dispatch_debug(
            &message.as_str().into(),
            &tags,
            &self.ignore_trace_calls(),
        );
        Ok(())
    }

    /// `handleExceptionRecord($record)`.
    fn handle_exception_record(&self, exception: &Value) {
        self.connector
            .get_errors_dispatcher()
            .dispatch_exception(exception);
    }

    /// `handleErrorRecord($record)`.
    fn handle_error_record(&self, record: &LogRecord) {
        let context = &record.context;
        let get = |name: &str| {
            context
                .get(&Key::from(name))
                .filter(|value| !matches!(value, Value::Null))
        };
        let message = get("message")
            .cloned()
            .unwrap_or_else(|| record.message.as_str().into());
        let file = get("file").and_then(optional_string);
        self.connector.get_errors_dispatcher().dispatch_error(
            &get("code").cloned().unwrap_or(Value::Null),
            &message,
            file.as_deref(),
            get("line").map(ops::to_int),
            &self.ignore_trace_calls(),
        );
    }

    /// `getRecordTags($record)`: the tags (from the first tags key in the
    /// context, or the PSR-3 level) and the context without them.
    fn get_record_tags(&self, record: &LogRecord) -> (Value, PhpArray) {
        let mut tags = None;
        let mut filtered_context = PhpArray::new();
        if !record.context.is_empty() {
            filtered_context = record.context.clone();
            for key in &self.options.debug_tags_keys_in_context {
                if let Some(value) = filtered_context
                    .get(key)
                    .filter(|value| !matches!(value, Value::Null))
                {
                    tags = Some(value.clone());
                    if *key == Key::Int(0) {
                        filtered_context = array_shift(&filtered_context);
                    } else {
                        filtered_context.remove(key);
                    }
                    break;
                }
            }
        }
        let tags = tags.unwrap_or_else(|| Value::from(record.level.to_psr_log_level().to_string()));
        (tags, filtered_context)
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

impl AbstractProcessingHandler for PhpConsoleHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    /// `new LineFormatter('%message%')`.
    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(LineFormatter::new(Some("%message%"), None)))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        if record.level.is_lower_than(Level::Notice) {
            return self.handle_debug_record(&record);
        }
        match record.context.get(&Key::from("exception")) {
            Some(exception) if ThrowableObject::of(exception).is_some() => {
                self.handle_exception_record(exception);
            }
            _ => self.handle_error_record(&record),
        }
        Ok(())
    }
}

processing_handler!(
    PhpConsoleHandler,
    reset = reset_handler,
    handle = handle_record
);
