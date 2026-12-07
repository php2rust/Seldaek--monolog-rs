//! `WebRequestRecognizerTrait`, and the PHP request functions that the
//! browser handlers call.
//!
//! PHP's handlers read `PHP_SAPI` and `$_SERVER`, and call `header()`,
//! `headers_sent()`, `headers_list()` and `echo`. A Rust program has no
//! SAPI, so the web server or framework gives these to the handler as a
//! [`WebRequest`]. [`CliRequest`] is PHP's command line: not a web
//! request.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/WebRequestRecognizerTrait.php

use std::fmt;
use std::io::{self, Write as _};
#[expect(
    clippy::disallowed_types,
    reason = "the request is a handle: the handler and the server hold the same one"
)]
use std::sync::Arc;

/// The current request and response, as PHP's SAPI gives them.
pub trait WebRequest: Send + Sync + fmt::Debug {
    /// `isWebRequest()`: `PHP_SAPI` is not `cli` or `phpdbg`.
    fn is_web_request(&self) -> bool;

    /// `$_SERVER[$name]`, or `None` when it is not set.
    fn server(&self, name: &str) -> Option<String>;

    /// `headers_sent()`.
    fn headers_sent(&self) -> bool;

    /// `header($line)`: adds the response header `Name: value`.
    fn header(&self, line: &str);

    /// `headers_list()`: the response headers so far.
    fn headers_list(&self) -> Vec<String>;

    /// `echo $output`: writes to the response body.
    fn echo(&self, output: &[u8]);
}

/// A [`WebRequest`], shared as the handler and the server hold it.
#[expect(
    clippy::disallowed_types,
    reason = "the request is a handle: the handler and the server hold the same one"
)]
pub type SharedWebRequest = Arc<dyn WebRequest>;

/// PHP's command line (`PHP_SAPI === 'cli'`): no request, no headers.
#[derive(Debug, Default, Clone, Copy)]
pub struct CliRequest;

impl WebRequest for CliRequest {
    fn is_web_request(&self) -> bool {
        false
    }

    fn server(&self, _name: &str) -> Option<String> {
        None
    }

    /// The CLI writes its output at once, so headers count as sent.
    fn headers_sent(&self) -> bool {
        true
    }

    fn header(&self, _line: &str) {}

    fn headers_list(&self) -> Vec<String> {
        Vec::new()
    }

    fn echo(&self, output: &[u8]) {
        // `echo` on the CLI writes to the standard output; PHP ignores a
        // failed write.
        let _ = io::stdout().lock().write_all(output);
    }
}

/// The CLI request, shared.
#[must_use]
pub fn cli_request() -> SharedWebRequest {
    #[expect(
        clippy::disallowed_types,
        reason = "the request is a handle: the handler and the server hold the same one"
    )]
    let request: SharedWebRequest = Arc::new(CliRequest);
    request
}
