//! A curl client for the tests: it records each request and answers
//! with a fixed response, as PHPUnit's mocks of `send()` stop the
//! request.
//!
//! Upstream: none

use std::sync::Mutex;

use monolog::handler::curl::{CurlClient, CurlError, CurlRequest};

/// Records requests; answers `response`.
#[derive(Debug)]
pub struct RecordingClient {
    /// The requests, in order.
    pub requests: Mutex<Vec<CurlRequest>>,
    /// The answer to each request.
    pub response: Result<Vec<u8>, CurlError>,
}

impl RecordingClient {
    /// A client that answers `body`.
    pub fn answering(body: &str) -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
            response: Ok(body.as_bytes().to_vec()),
        }
    }
}

impl CurlClient for RecordingClient {
    fn exec(&self, request: &CurlRequest) -> Result<Vec<u8>, CurlError> {
        self.requests.lock().unwrap().push(request.clone());
        self.response.clone()
    }
}
