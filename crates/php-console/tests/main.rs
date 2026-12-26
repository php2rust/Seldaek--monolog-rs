//! The php-console/php-console tests, as one test binary.
//!
//! Upstream: none

#![allow(
    non_snake_case,
    reason = "test names keep their upstream PHPUnit names"
)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::disallowed_types,
    reason = "tests"
)]

mod connector_test;
mod dispatcher;
mod dumper_test;
mod handler_test;
mod helper_test;
mod psr_logger_test;
mod storage;
mod support;
