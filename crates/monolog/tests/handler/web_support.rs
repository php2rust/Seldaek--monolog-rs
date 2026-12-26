//! A web request for the browser handler tests. The upstream tests
//! override `isWebRequest()` (true) and `sendHeader()` (keeps the
//! headers), and set `$_SERVER`.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use php2rs_seldaek_monolog::handler::web_request::{SharedWebRequest, WebRequest};

/// A web request that keeps the headers and the output.
#[derive(Debug, Default)]
pub struct RecordingRequest {
    /// `$_SERVER`.
    pub server: HashMap<String, String>,
    /// The response headers that are set before the handler runs.
    pub response_headers: Vec<String>,
    /// What `header()` got: name and content, in order.
    pub headers: Mutex<Vec<(String, String)>>,
    /// What `echo` wrote.
    pub output: Mutex<Vec<u8>>,
}

impl RecordingRequest {
    /// A request with `HTTP_USER_AGENT` set to `agent`.
    pub fn with_agent(agent: &str) -> Arc<Self> {
        let mut request = Self::default();
        request
            .server
            .insert("HTTP_USER_AGENT".to_owned(), agent.to_owned());
        Arc::new(request)
    }

    /// `getHeaders()`: the headers as a map, a later one with the same
    /// name replacing the earlier one.
    pub fn get_headers(&self) -> Vec<(String, String)> {
        let mut map: Vec<(String, String)> = Vec::new();
        for (name, content) in self.headers.lock().unwrap().iter() {
            if let Some(entry) = map.iter_mut().find(|(n, _)| n == name) {
                entry.1.clone_from(content);
            } else {
                map.push((name.clone(), content.clone()));
            }
        }
        map
    }

    /// The request as the handler takes it.
    pub fn shared(self: &Arc<Self>) -> SharedWebRequest {
        self.clone()
    }
}

impl WebRequest for RecordingRequest {
    fn is_web_request(&self) -> bool {
        true
    }

    fn server(&self, name: &str) -> Option<String> {
        self.server.get(name).cloned()
    }

    fn headers_sent(&self) -> bool {
        false
    }

    fn header(&self, line: &str) {
        let (name, content) = line.split_once(": ").unwrap();
        self.headers
            .lock()
            .unwrap()
            .push((name.to_owned(), content.to_owned()));
    }

    fn headers_list(&self) -> Vec<String> {
        self.response_headers.clone()
    }

    fn echo(&self, output: &[u8]) {
        self.output.lock().unwrap().extend_from_slice(output);
    }
}
