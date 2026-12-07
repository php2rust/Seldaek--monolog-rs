//! `Monolog\Handler\Curl`: HTTP requests for the handlers that PHP sends
//! with the curl extension.
//!
//! Upstream: none

mod client;
mod util;

pub use self::client::{CurlClient, CurlError, CurlRequest, SharedCurlClient, UreqClient};
pub use self::util::execute;
