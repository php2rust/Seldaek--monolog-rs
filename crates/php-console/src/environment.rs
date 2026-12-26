//! The PHP request that the library reads and answers: PHP's SAPI,
//! `$_COOKIE`, `$_SERVER`, `$_POST`, `$_SESSION`, `setcookie()`,
//! `header()`, `headers_sent()` and `echo`.
//!
//! A Rust web server gives these as an [`Environment`]. [`CliEnvironment`]
//! is PHP's command line: there is no request, so the connector has no
//! client.
//!
//! Upstream: none

use std::fmt;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::{PhpArray, PhpString};

/// The request and response of one PHP request.
pub trait Environment: Send + Sync {
    /// `PHP_SAPI == 'cli'`.
    fn is_cli(&self) -> bool;

    /// `$_COOKIE[$name]`.
    fn cookie(&self, name: &str) -> Option<PhpString>;

    /// `$_SERVER[$name]`.
    fn server(&self, name: &str) -> Option<PhpString>;

    /// `$_POST`.
    fn post(&self) -> PhpArray;

    /// `setcookie($name, $value, 0, $path)`: whether the cookie could be
    /// set.
    fn set_cookie(&self, name: &str, value: &str, path: &str) -> bool;

    /// `headers_sent($file, $line)`: where the output started, if headers
    /// can no longer be sent.
    fn headers_sent(&self) -> Option<(String, i64)>;

    /// `header($line)`.
    fn header(&self, line: &str);

    /// `echo $bytes`.
    fn echo(&self, bytes: &[u8]);

    /// `$_SESSION`, started on first use.
    fn session(&self) -> &Mutex<PhpArray>;
}

impl fmt::Debug for dyn Environment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Environment")
    }
}

/// PHP's command line: no cookies, server values, post data or output.
#[derive(Debug, Default)]
pub struct CliEnvironment {
    session: Mutex<PhpArray>,
}

impl Environment for CliEnvironment {
    fn is_cli(&self) -> bool {
        true
    }

    fn cookie(&self, _name: &str) -> Option<PhpString> {
        None
    }

    fn server(&self, _name: &str) -> Option<PhpString> {
        None
    }

    fn post(&self) -> PhpArray {
        PhpArray::new()
    }

    fn set_cookie(&self, _name: &str, _value: &str, _path: &str) -> bool {
        true
    }

    fn headers_sent(&self) -> Option<(String, i64)> {
        None
    }

    fn header(&self, _line: &str) {}

    fn echo(&self, _bytes: &[u8]) {}

    fn session(&self) -> &Mutex<PhpArray> {
        &self.session
    }
}
