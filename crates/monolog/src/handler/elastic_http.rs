//! An Elasticsearch REST client over HTTP, for `ElasticsearchHandler`
//! and `ElasticaHandler`.
//!
//! PHP's handlers take an elasticsearch-php or Elastica client. The
//! official `elasticsearch` crate has only alpha releases and is async,
//! so [`ElasticHttpClient`] sends the few requests the handlers need
//! with `ureq`: the bulk API, and requests on documents and indices for
//! tests. The user name and password of the URL go in a basic
//! `Authorization` header, as both PHP clients send them.
//!
//! Upstream: none

#[expect(
    clippy::disallowed_types,
    reason = "the clones of a client share its last response, as PHP shares the client object"
)]
use std::sync::Arc;
use std::sync::Mutex;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::value::{Thrown, Value, json};
use ureq::Agent;
use ureq::http::{Method, Request, StatusCode, Uri};

use crate::shared::lock;
use crate::utils;

/// `Elastic\Transport\Exception\NoNodeAvailableException`.
const NO_NODE_AVAILABLE: &str = "Elastic\\Transport\\Exception\\NoNodeAvailableException";

/// A response: its HTTP status and its JSON body (`null` when the body
/// is not JSON).
#[derive(Debug, Clone, PartialEq)]
pub struct ElasticResponse {
    /// The HTTP status.
    pub status: u16,
    /// `json_decode($body, true)`.
    pub body: Value,
}

/// The last response, shared by the clones of a client.
#[expect(
    clippy::disallowed_types,
    reason = "the clones of a client share its last response, as PHP shares the client object"
)]
type SharedResponse = Arc<Mutex<Option<ElasticResponse>>>;

/// Requests to one Elasticsearch node.
#[derive(Debug, Clone)]
pub struct ElasticHttpClient {
    agent: Agent,
    /// `scheme://host:port`, without the user name and password.
    base: String,
    /// `Basic base64(user:password)`.
    authorization: Option<String>,
    /// The transport's last response.
    last_response: SharedResponse,
}

impl ElasticHttpClient {
    /// A client for the node at `url`, such as
    /// `http://elastic:changeme@127.0.0.1:9200`.
    pub fn new(url: &str) -> Result<Self, Thrown> {
        let uri: Uri = url.parse().map_err(|_| {
            Thrown::new("InvalidArgumentException", format!("Invalid URL {url}"), 0)
        })?;
        let authority = uri.authority().ok_or_else(|| {
            Thrown::new("InvalidArgumentException", format!("Invalid URL {url}"), 0)
        })?;
        let (userinfo, host) = match authority.as_str().rsplit_once('@') {
            Some((userinfo, host)) => (Some(userinfo), host),
            None => (None, authority.as_str()),
        };
        let scheme = uri.scheme_str().unwrap_or("http");
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .new_agent();
        Ok(Self {
            agent,
            base: format!("{scheme}://{host}"),
            authorization: userinfo.map(|userinfo| format!("Basic {}", STANDARD.encode(userinfo))),
            last_response: SharedResponse::default(),
        })
    }

    /// Sends a request to `path` (such as `/_bulk`). A failure to reach
    /// the node is a `NoNodeAvailableException`; an HTTP error status is
    /// an answer, not a failure.
    pub fn request(
        &self,
        method: Method,
        path: &str,
        content_type: &str,
        body: Vec<u8>,
    ) -> Result<ElasticResponse, Thrown> {
        let mut builder = Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.base))
            .header("Accept", "application/json")
            .header("Content-Type", content_type);
        if let Some(authorization) = &self.authorization {
            builder = builder.header("Authorization", authorization);
        }
        let request = builder
            .body(body)
            .map_err(|error| Thrown::new("InvalidArgumentException", error.to_string(), 0))?;
        let mut response = self.agent.run(request).map_err(|_| no_node_available())?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .read_to_vec()
            .map_err(|_| no_node_available())?;
        let response = ElasticResponse {
            status,
            body: json::decode_assoc(&body, 512, false).unwrap_or(Value::Null),
        };
        *lock(&self.last_response) = Some(response.clone());
        Ok(response)
    }

    /// `getTransport()->getLastResponse()`: the last response of this
    /// client or one of its clones.
    pub fn last_response(&self) -> Option<ElasticResponse> {
        lock(&self.last_response).clone()
    }

    /// `bulk(['body' => $lines])`: the lines as NDJSON to `/_bulk`. An
    /// HTTP error status is a `ClientResponseException` (4xx) or a
    /// `ServerResponseException` (5xx), as elasticsearch-php 8 throws.
    pub fn bulk(&self, lines: &[Value]) -> Result<Value, Thrown> {
        let mut body = Vec::new();
        for line in lines {
            body.extend_from_slice(utils::json_encode(line, None, false)?.as_bytes());
            body.push(b'\n');
        }
        let response = self.request(Method::POST, "/_bulk", "application/x-ndjson", body)?;
        response_error(&response).map_or(Ok(response.body), Err)
    }
}

/// `NoNodeAvailableException`, with elasticsearch-php's message for one
/// node.
fn no_node_available() -> Thrown {
    Thrown::new(
        NO_NODE_AVAILABLE,
        "No alive nodes. All the 1 nodes seem to be down.",
        0,
    )
}

/// The exception elasticsearch-php 8 throws for an HTTP error status.
fn response_error(response: &ElasticResponse) -> Option<Thrown> {
    let class = match response.status {
        400..=499 => "Elastic\\Elasticsearch\\Exception\\ClientResponseException",
        500..=599 => "Elastic\\Elasticsearch\\Exception\\ServerResponseException",
        _ => return None,
    };
    let reason = StatusCode::from_u16(response.status)
        .ok()
        .and_then(|status| status.canonical_reason())
        .unwrap_or("");
    let body = utils::json_encode(&response.body, None, true).unwrap_or_default();
    Some(Thrown::new(
        class,
        format!("{} {reason}: {body}", response.status),
        response.status.into(),
    ))
}
