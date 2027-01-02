//! An unofficial Rust port of
//! [php-console/php-console](https://github.com/barbushin/php-console) 3.1.8:
//! sends debug data and errors to the PHP Console browser extension in response
//! headers.
//!
//! ```
//! use php2rs_compatibility_tools::value::Value;
//! use php2rs_php_console_php_console::{Helper, dispatcher::IgnoreTraceCalls};
//!
//! Helper::register(None, None).unwrap();
//! // Goes to the browser when the request comes from an active client.
//! Helper::debug(&Value::Int(42), &"answer".into(), &IgnoreTraceCalls::default());
//! ```
//!
//! It never runs the PHP code that a client sends.
//!
//! The [list of differences from PHP][differences] is in the repository.
//!
//! [differences]: https://github.com/php2rust/Seldaek--monolog-rs/blob/main/crates/php-console/docs/differences.md
//!
//! Upstream: none

mod auth;
mod connector;
pub mod dispatcher;
mod dumper;
mod environment;
mod handler;
mod helper;
mod php;
mod psr_logger;
pub mod storage;

pub use self::auth::{Auth, PASSWORD_HASH_SALT};
pub use self::connector::{
    CLIENT_ENCODING, CLIENT_HEADERS_LIMIT, CLIENT_INFO_COOKIE, ClientAuth, Connector, DebugMessage,
    ErrorMessage, HEADER_NAME, Message, PHP_HEADERS_SIZE, POST_VAR_NAME, POSTPONE_HEADER_NAME,
    POSTPONE_REQUESTS_LIMIT, SERVER_COOKIE, SERVER_PROTOCOL, ServerAuthStatus, SharedConnector,
    SharedDebug, SharedDumper, SharedEnvironment, SharedErrors, TraceCall,
};
pub use self::dumper::Dumper;
pub use self::environment::{CliEnvironment, Environment};
pub use self::handler::{
    ERRORS_RECURSION_LIMIT, ExceptionsHandler, Handler, restore_exception_handler,
    set_exception_handler, uncaught_exception,
};
pub use self::helper::Helper;
pub use self::psr_logger::{PsrLogger, debug_level, error_level};

/// Runs the example of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
