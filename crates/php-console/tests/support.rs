//! A request for the tests: PHP's superglobals and response functions,
//! with what the connector sent kept for the assertions.
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::value::{PhpArray, PhpString};
use php2rs_php_console_php_console::{CLIENT_INFO_COOKIE, Connector, Environment, SharedConnector};

/// A web request.
#[derive(Debug, Default)]
pub struct FakeEnvironment {
    pub cookies: BTreeMap<String, String>,
    pub server: BTreeMap<String, String>,
    pub post: PhpArray,
    pub headers_sent_at: Option<(String, i64)>,
    pub headers: Mutex<Vec<String>>,
    pub output: Mutex<Vec<u8>>,
    pub session: Mutex<PhpArray>,
}

impl FakeEnvironment {
    /// A request from a PHP Console client: the client cookie holds
    /// `client_json`.
    pub fn with_client(client_json: &str) -> Self {
        let mut environment = Self::default();
        environment.cookies.insert(
            CLIENT_INFO_COOKIE.to_owned(),
            STANDARD.encode(client_json.as_bytes()),
        );
        environment
    }
}

impl Environment for FakeEnvironment {
    fn is_cli(&self) -> bool {
        false
    }

    fn cookie(&self, name: &str) -> Option<PhpString> {
        self.cookies.get(name).map(|value| value.as_str().into())
    }

    fn server(&self, name: &str) -> Option<PhpString> {
        self.server.get(name).map(|value| value.as_str().into())
    }

    fn post(&self) -> PhpArray {
        self.post.clone()
    }

    fn set_cookie(&self, _name: &str, _value: &str, _path: &str) -> bool {
        true
    }

    fn headers_sent(&self) -> Option<(String, i64)> {
        self.headers_sent_at.clone()
    }

    fn header(&self, line: &str) {
        self.headers.lock().unwrap().push(line.to_owned());
    }

    fn echo(&self, bytes: &[u8]) {
        self.output.lock().unwrap().extend_from_slice(bytes);
    }

    fn session(&self) -> &Mutex<PhpArray> {
        &self.session
    }
}

/// A connector with an active client.
pub fn active_connector() -> SharedConnector {
    Connector::new(Arc::new(FakeEnvironment::with_client("{\"protocol\":5}"))).unwrap()
}
