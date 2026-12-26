//! Port of monolog/monolog 3.14.0: the `Logger`, its records and levels,
//! the handler and formatter contracts, and the first handlers and
//! formatters. See README.md for the contract; nothing outside it is
//! claimed.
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
