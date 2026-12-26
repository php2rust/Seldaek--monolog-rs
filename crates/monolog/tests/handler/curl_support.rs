//! A curl client for the tests: it records each request and answers
//! with a fixed response, as PHPUnit's mocks of `send()` stop the
//! request.
//!
//! Upstream: none

use std::sync::Mutex;

use php2rs_compatibility_tools::date;
use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use php2rs_seldaek_monolog::handler::curl::{CurlClient, CurlError, CurlRequest};
use php2rs_seldaek_monolog::{JsonSerializableDateTimeImmutable, Level, LogRecord};

use crate::support::{Record, array};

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

/// A record as `oracle/recorders/http_handlers.php` makes it: dated
/// 2022-02-22 00:00:00.123456 UTC, with `ip` in `extra`.
pub fn recorded_record(
    level: Level,
    message: &'static str,
    context: PhpArray,
    channel: &'static str,
) -> LogRecord {
    let zone = date::DateTimeZone::utc();
    let datetime = JsonSerializableDateTimeImmutable::from_date(
        true,
        date::DateTimeImmutable::new("2022-02-22 00:00:00.123456", Some(&zone)).unwrap(),
    );
    Record {
        level,
        message,
        context,
        channel,
        datetime: Some(datetime),
        extra: array([("ip", "127.0.0.1".into())]),
    }
    .build()
}

/// The recorded case `name` of `tests/data/http_handlers.json`.
pub fn recorded(name: &str) -> Value {
    let data =
        json::decode_assoc(include_bytes!("../data/http_handlers.json"), 512, false).unwrap();
    data.as_array()
        .and_then(|cases| cases.get(&name.into()))
        .cloned()
        .unwrap()
}

/// The curl requests PHP made in the recorded case `name`.
pub fn recorded_requests(name: &str) -> Vec<CurlRequest> {
    let text = |request: &PhpArray, key: &str| {
        request
            .get(&key.into())
            .and_then(Value::to_php_string)
            .map_or_default(|text| text.as_bytes().to_vec())
    };
    recorded(name)
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|(_, request)| request.as_array())
        .map(|request| CurlRequest {
            url: String::from_utf8(text(request, "url")).unwrap(),
            headers: request
                .get(&"headers".into())
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |headers| {
                    headers
                        .iter()
                        .filter_map(|(_, header)| header.to_php_string())
                        .map(|header| header.to_string_lossy().into_owned())
                        .collect()
                }),
            post_fields: text(request, "body"),
        })
        .collect()
}

/// The requests `client` made.
pub fn requests(client: &RecordingClient) -> Vec<CurlRequest> {
    client.requests.lock().unwrap().clone()
}
