//! An unofficial Rust port of
//! [monolog/monolog](https://github.com/Seldaek/monolog) 3.14.0: the Monolog
//! logger with its handlers, formatters and processors.
//!
//! ```
//! use std::sync::Arc;
//!
//! use php2rs_php_fig_log::LoggerInterface;
//! use php2rs_seldaek_monolog::handler::TestHandler;
//! use php2rs_seldaek_monolog::{Level, Logger};
//!
//! let handler = Arc::new(TestHandler::new(Level::Debug, true).unwrap());
//! let logger = Logger::new("app");
//! logger.push_handler(handler.clone());
//! logger.warning("disk almost full", Vec::new());
//! assert!(handler.has_records(Level::Warning).unwrap());
//! ```
//!
//! The [list of differences from PHP][differences] is in the repository.
//!
//! [differences]: https://github.com/php2rust/Seldaek--monolog-rs/blob/main/crates/monolog/docs/differences.md
//!
//! PHP values in a record's context and extra are php2rs-compatibility-tools [`Value`]s
//! and [`PhpArray`]s. PHP objects are handles, so handlers, formatters and
//! processors are shared ([`SharedHandler`], [`SharedFormatter`],
//! [`SharedProcessor`]) and change their state through `&self`. What PHP
//! throws is a php2rs-compatibility-tools [`Thrown`].
//!
//! monolog/monolog copyright (c) Jordi Boggiano; MIT.
//!
//! Upstream: none
//!
//! [`Value`]: php2rs_compatibility_tools::value::Value
//! [`PhpArray`]: php2rs_compatibility_tools::value::PhpArray
//! [`Thrown`]: php2rs_compatibility_tools::value::Thrown

#![forbid(unsafe_code)]

pub mod attribute;
mod date_time_immutable;
pub mod error_handler;
mod filter_url;
pub mod formatter;
pub mod handler;
mod json_serializable_date_time_immutable;
mod level;
mod log_record;
mod logger;
#[cfg(unix)]
pub mod pcntl;
pub mod php_error;
pub mod processor;
mod registry;
mod resettable_interface;
mod shared;
pub mod signal_handler;
pub mod throwable;
pub mod utils;
mod wordwrap;

#[expect(deprecated, reason = "the deprecated alias is kept for old callers")]
pub use date_time_immutable::DateTimeImmutable;
pub use json_serializable_date_time_immutable::JsonSerializableDateTimeImmutable;
pub use level::{Level, LevelSpec};
pub use log_record::LogRecord;
pub use logger::{ClockInterface, ClockNow, ExceptionHandler, Logger};
pub use registry::{LoggerRef, Registry, SharedMonologLogger};
pub use resettable_interface::ResettableInterface;
pub use shared::{SharedFormatter, SharedHandler, SharedProcessor, shared};

/// Runs the example of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
