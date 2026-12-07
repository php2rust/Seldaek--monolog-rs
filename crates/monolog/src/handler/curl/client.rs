//! The curl calls the handlers make: `curl_init()`, `curl_setopt()` with
//! a URL, headers and POST fields, and `curl_exec()` with
//! `CURLOPT_RETURNTRANSFER`.
//!
//! [`UreqClient`] makes them with the `ureq` crate (rustls, Mozilla's
//! root certificates). Its errors carry the curl error code of the same
//! failure, so that the retries of `Curl\Util::execute()` happen for
//! the same failures; the error texts are ureq's, not curl's. A
//! [`CurlClient`] can be replaced, as PHPUnit's tests replace `send()`.
//!
//! Upstream: none

#[expect(
    clippy::disallowed_types,
    reason = "a client is shared by a handler and its caller"
)]
use std::sync::Arc;
use std::{fmt, io};

use ureq::Agent;

/// `CURLE_UNSUPPORTED_PROTOCOL`.
const CURLE_UNSUPPORTED_PROTOCOL: i64 = 1;
/// `CURLE_URL_MALFORMAT`.
const CURLE_URL_MALFORMAT: i64 = 3;
/// `CURLE_COULDNT_RESOLVE_HOST`.
pub const CURLE_COULDNT_RESOLVE_HOST: i64 = 6;
/// `CURLE_COULDNT_CONNECT`.
pub const CURLE_COULDNT_CONNECT: i64 = 7;
/// `CURLE_HTTP_NOT_FOUND` (`CURLE_HTTP_RETURNED_ERROR`).
pub const CURLE_HTTP_NOT_FOUND: i64 = 22;
/// `CURLE_READ_ERROR`.
pub const CURLE_READ_ERROR: i64 = 26;
/// `CURLE_OPERATION_TIMEOUTED`.
pub const CURLE_OPERATION_TIMEOUTED: i64 = 28;
/// `CURLE_HTTP_POST_ERROR`.
pub const CURLE_HTTP_POST_ERROR: i64 = 34;
/// `CURLE_SSL_CONNECT_ERROR`.
pub const CURLE_SSL_CONNECT_ERROR: i64 = 35;
/// `CURLE_SEND_ERROR`.
const CURLE_SEND_ERROR: i64 = 55;
/// `CURLE_RECV_ERROR`.
const CURLE_RECV_ERROR: i64 = 56;

/// A POST request: `CURLOPT_URL`, `CURLOPT_HTTPHEADER` and
/// `CURLOPT_POSTFIELDS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurlRequest {
    /// `CURLOPT_URL`.
    pub url: String,
    /// `CURLOPT_HTTPHEADER`: `Name: value` lines.
    pub headers: Vec<String>,
    /// `CURLOPT_POSTFIELDS`: the body; curl sends it as
    /// `application/x-www-form-urlencoded` unless a header says another
    /// type.
    pub post_fields: Vec<u8>,
}

/// `curl_errno()` and `curl_error()` after a failed `curl_exec()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurlError {
    /// `curl_errno($ch)`.
    pub errno: i64,
    /// `curl_error($ch)`.
    pub error: String,
}

/// Runs a request: `curl_exec($ch)`.
pub trait CurlClient: Send + Sync {
    /// The response body, whatever the HTTP status (curl without
    /// `CURLOPT_FAILONERROR`).
    fn exec(&self, request: &CurlRequest) -> Result<Vec<u8>, CurlError>;
}

impl fmt::Debug for dyn CurlClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CurlClient")
    }
}

/// A client, shared as PHP shares the handler object.
#[expect(
    clippy::disallowed_types,
    reason = "a client is shared by a handler and its caller"
)]
pub type SharedCurlClient = Arc<dyn CurlClient>;

/// Requests with `ureq`.
#[derive(Debug, Clone)]
pub struct UreqClient {
    agent: Agent,
}

impl Default for UreqClient {
    fn default() -> Self {
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .new_agent();
        Self { agent }
    }
}

impl CurlClient for UreqClient {
    fn exec(&self, request: &CurlRequest) -> Result<Vec<u8>, CurlError> {
        let mut post = self.agent.post(&request.url);
        let mut has_content_type = false;
        for header in &request.headers {
            if let Some((name, value)) = header.split_once(':') {
                has_content_type |= name.trim().eq_ignore_ascii_case("content-type");
                post = post.header(name.trim(), value.trim());
            }
        }
        if !has_content_type {
            post = post.header("Content-Type", "application/x-www-form-urlencoded");
        }
        let mut response = post
            .send(request.post_fields.as_slice())
            .map_err(|error| curl_error(&error))?;
        response
            .body_mut()
            .read_to_vec()
            .map_err(|error| curl_error(&error))
    }
}

/// The curl error code of a ureq error.
fn curl_error(error: &ureq::Error) -> CurlError {
    let errno = match error {
        ureq::Error::HostNotFound => CURLE_COULDNT_RESOLVE_HOST,
        ureq::Error::ConnectionFailed | ureq::Error::ConnectProxyFailed(_) => CURLE_COULDNT_CONNECT,
        ureq::Error::Timeout(_) => CURLE_OPERATION_TIMEOUTED,
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) | ureq::Error::TlsRequired => {
            CURLE_SSL_CONNECT_ERROR
        }
        ureq::Error::BadUri(_) | ureq::Error::Http(_) => CURLE_URL_MALFORMAT,
        ureq::Error::Io(io) => match io.kind() {
            io::ErrorKind::ConnectionRefused => CURLE_COULDNT_CONNECT,
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => CURLE_OPERATION_TIMEOUTED,
            io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset => CURLE_SEND_ERROR,
            _ => CURLE_RECV_ERROR,
        },
        _ => CURLE_UNSUPPORTED_PROTOCOL,
    };
    CurlError {
        errno,
        error: error.to_string(),
    }
}
