//! The ported PHPUnit tests of monolog/monolog, as one test binary.
//!
//! Upstream: none

#![allow(
    clippy::disallowed_types,
    clippy::expect_used,
    clippy::similar_names,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, handlers shared as in PHP, and a panic is a test failure"
)]

mod attribute;
mod error_handler_test;
mod formatter;
mod handler;
mod level_test;
mod logger_test;
mod processor;
mod psr_log_compat_test;
mod registry_test;
mod signal_handler_test;
mod support;
mod utils_test;
