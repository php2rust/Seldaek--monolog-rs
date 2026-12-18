//! The ported PHPUnit tests of graylog2/gelf-php, as one test binary.
//!
//! Upstream: none

#![allow(
    clippy::disallowed_types,
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, objects shared as in PHP, and a panic is a test failure"
)]

mod encoder;
mod logger_test;
mod message_test;
mod message_validator_test;
mod publisher_test;
mod support;
mod transport;
