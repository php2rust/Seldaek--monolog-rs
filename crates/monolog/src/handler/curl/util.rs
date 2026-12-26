//! `Curl\Util::execute()`: runs a request, retrying the failures that
//! may pass.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/Curl/Util.php

use php2rs_compatibility_tools::value::Thrown;

use super::client::{
    CURLE_COULDNT_CONNECT, CURLE_COULDNT_RESOLVE_HOST, CURLE_HTTP_NOT_FOUND, CURLE_HTTP_POST_ERROR,
    CURLE_OPERATION_TIMEOUTED, CURLE_READ_ERROR, CURLE_SSL_CONNECT_ERROR, CurlClient, CurlRequest,
};

/// `$retriableErrorCodes`.
const RETRIABLE_ERROR_CODES: [i64; 7] = [
    CURLE_COULDNT_RESOLVE_HOST,
    CURLE_COULDNT_CONNECT,
    CURLE_HTTP_NOT_FOUND,
    CURLE_READ_ERROR,
    CURLE_OPERATION_TIMEOUTED,
    CURLE_HTTP_POST_ERROR,
    CURLE_SSL_CONNECT_ERROR,
];

/// `Util::execute($ch, $retries)` (PHP's default is 5 retries): the
/// response, or `None` (PHP's false) when `retries` is 0. A failure
/// that is not retriable, or the last one, is a `RuntimeException`.
pub fn execute(
    client: &dyn CurlClient,
    request: &CurlRequest,
    mut retries: u32,
) -> Result<Option<Vec<u8>>, Thrown> {
    while retries > 0 {
        retries -= 1;
        match client.exec(request) {
            Ok(response) => return Ok(Some(response)),
            Err(error) => {
                if !RETRIABLE_ERROR_CODES.contains(&error.errno) || retries == 0 {
                    return Err(Thrown::new(
                        "RuntimeException",
                        format!("Curl error (code {}): {}", error.errno, error.error),
                        0,
                    ));
                }
            }
        }
    }
    Ok(None)
}
