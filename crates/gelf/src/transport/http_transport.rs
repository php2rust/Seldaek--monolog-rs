//! `Gelf\Transport\HttpTransport`: a message in an HTTP POST, written
//! on a kept-alive TCP (or SSL) connection.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Transport/HttpTransport.php

use std::sync::Mutex;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::string::trim;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, url};

use super::{
    AbstractTransport, SocketClient, SslOptions, StreamSocketClient, TransportInterface, lock,
};
use crate::MessageInterface;
use crate::encoder::{JsonEncoder, SharedEncoder, shared_encoder};

/// `DEFAULT_HOST`.
const DEFAULT_HOST: &str = "127.0.0.1";
/// `DEFAULT_PORT`.
const DEFAULT_PORT: i64 = 12202;
/// `DEFAULT_PATH`.
const DEFAULT_PATH: &str = "/gelf";
/// `AUTO_SSL_PORT`.
const AUTO_SSL_PORT: i64 = 443;

/// `HttpTransport`: a message in an HTTP POST, written on a kept-alive TCP (or
/// SSL) connection.
#[derive(Debug)]
pub struct HttpTransport {
    transport: AbstractTransport,
    host: String,
    port: i64,
    path: String,
    ssl_options: Option<SslOptions>,
    socket_client: Mutex<Box<dyn SocketClient>>,
    authentication: Mutex<Option<String>>,
    proxy: Mutex<Option<(String, bool)>>,
}

impl Default for HttpTransport {
    fn default() -> Self {
        Self::new(DEFAULT_HOST, DEFAULT_PORT, DEFAULT_PATH, None)
    }
}

/// `InvalidArgumentException`.
fn invalid_argument(message: String) -> Thrown {
    Thrown::new("InvalidArgumentException", message, 0)
}

impl HttpTransport {
    /// `new HttpTransport($host, $port, $path, $sslOptions)`: port 443
    /// without SSL options uses the default ones.
    pub fn new(host: &str, port: i64, path: &str, ssl_options: Option<SslOptions>) -> Self {
        let ssl_options = match ssl_options {
            None if port == AUTO_SSL_PORT => Some(SslOptions::default()),
            other => other,
        };
        let transport = Self {
            transport: AbstractTransport::new(shared_encoder(JsonEncoder)),
            host: host.to_owned(),
            port,
            path: path.to_owned(),
            ssl_options,
            socket_client: Mutex::new(Box::new(StreamSocketClient::new(
                "tcp",
                host,
                port,
                PhpArray::new(),
            ))),
            authentication: Mutex::new(None),
            proxy: Mutex::new(None),
        };
        transport.set_socket_client(Box::new(StreamSocketClient::new(
            transport.get_scheme(),
            host,
            port,
            transport.get_context(),
        )));
        transport
    }

    /// `HttpTransport::fromUrl($url, $sslOptions)`: an `http` or `https`
    /// URL, with its port, path, user name and password. Another URL is
    /// an `InvalidArgumentException`.
    pub fn from_url(url_text: &str, ssl_options: Option<SslOptions>) -> Result<Self, Thrown> {
        let parsed = url::parse_url(url_text.as_bytes())
            .filter(|parsed| parsed.host.is_some() && parsed.scheme.is_some())
            .ok_or_else(|| invalid_argument(format!("{url_text} is not a valid URL")))?;
        let text = |bytes: &Option<Vec<u8>>| {
            bytes
                .as_ref()
                .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        };

        // check it's http or https
        let scheme = text(&parsed.scheme)
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(scheme.as_str(), "http" | "https") {
            return Err(invalid_argument(format!(
                "{url_text} is not a valid http/https URL"
            )));
        }

        // setup defaults; change some defaults for https
        let (ssl_options, port) = if scheme == "https" {
            (Some(ssl_options.unwrap_or_default()), 443)
        } else {
            (ssl_options, 80)
        };

        let transport = Self::new(
            &text(&parsed.host).unwrap_or_default(),
            parsed.port.unwrap_or(port),
            &text(&parsed.path).unwrap_or_default(),
            ssl_options,
        );

        // add optional authentication
        if let Some(user) = text(&parsed.user).filter(|user| !user.is_empty() && user != "0") {
            transport.set_authentication(&user, &text(&parsed.pass).unwrap_or_default());
        }
        Ok(transport)
    }

    /// The `host` property.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The `port` property.
    pub const fn port(&self) -> i64 {
        self.port
    }

    /// The `path` property.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The `sslOptions` property.
    pub const fn ssl_options(&self) -> Option<&SslOptions> {
        self.ssl_options.as_ref()
    }

    /// The `authentication` property: `user:password`.
    pub fn authentication(&self) -> Option<String> {
        lock(&self.authentication).clone()
    }

    /// Replaces the socket client, as PHPUnit's tests replace the
    /// `socketClient` property.
    pub fn set_socket_client(&self, socket_client: Box<dyn SocketClient>) {
        *lock(&self.socket_client) = socket_client;
    }

    /// `setAuthentication($username, $password)`: basic authentication.
    pub fn set_authentication(&self, username: &str, password: &str) {
        *lock(&self.authentication) = Some(format!("{username}:{password}"));
    }

    /// `setProxy($proxyUri, $requestFullUri)`: the `http` options of the
    /// stream context. PHP's socket transports do not read them, and
    /// neither does the socket client here.
    pub fn set_proxy(&self, proxy_uri: &str, request_full_uri: bool) -> Result<(), Thrown> {
        *lock(&self.proxy) = Some((proxy_uri.to_owned(), request_full_uri));
        let context = self.get_context();
        lock(&self.socket_client).set_context(context)
    }

    /// `setMessageEncoder($encoder)`.
    pub fn set_message_encoder(&self, encoder: SharedEncoder) -> &Self {
        self.transport.set_message_encoder(encoder);
        self
    }

    /// `getMessageEncoder()`.
    pub fn get_message_encoder(&self) -> SharedEncoder {
        self.transport.get_message_encoder()
    }

    /// `readResponseHeaders()`: reads until the blank line after the
    /// headers, or the end.
    fn read_response_headers(client: &mut dyn SocketClient) -> Result<Vec<u8>, Thrown> {
        let chunk_size = 1024; // number of bytes to read at once
        let delimiter = b"\r\n\r\n"; // delimiter between headers and response
        let mut response = Vec::new();
        loop {
            let chunk = client.read(chunk_size)?;
            response.extend_from_slice(&chunk);
            if chunk
                .windows(delimiter.len())
                .any(|window| window == delimiter)
                || chunk.is_empty()
            {
                break;
            }
        }
        let end = response
            .windows(delimiter.len())
            .position(|window| window == delimiter)
            .unwrap_or(response.len());
        response.truncate(end);
        Ok(response)
    }

    /// `getScheme()`.
    const fn get_scheme(&self) -> &'static str {
        if self.ssl_options.is_none() {
            "tcp"
        } else {
            "ssl"
        }
    }

    /// `getContext()`: the SSL options and the proxy as a stream
    /// context.
    pub fn get_context(&self) -> PhpArray {
        let mut options = self
            .ssl_options
            .as_ref()
            .map_or_else(PhpArray::new, |ssl| ssl.to_stream_context(Some(&self.host)));
        if let Some((proxy_uri, request_full_uri)) = &*lock(&self.proxy) {
            let mut http = PhpArray::new();
            http.insert("proxy", proxy_uri.as_str().into());
            http.insert("request_fulluri", (*request_full_uri).into());
            options.insert("http", Value::Array(http));
        }
        options
    }

    /// `setConnectTimeout($timeout)`: in seconds. An error when the connection
    /// is already open.
    pub fn set_connect_timeout(&self, timeout: i64) -> Result<(), Thrown> {
        lock(&self.socket_client).set_connect_timeout(timeout)
    }

    /// `getConnectTimeout()`.
    pub fn get_connect_timeout(&self) -> i64 {
        lock(&self.socket_client).get_connect_timeout()
    }
}

/// `preg_match($pattern, $subject)` with a pattern known to compile.
fn matches(pattern: &[u8], subject: &[u8]) -> bool {
    Pcre::new(pattern)
        .ok()
        .and_then(|pattern| pattern.is_match(subject).ok())
        .unwrap_or(false)
}

impl TransportInterface for HttpTransport {
    /// The bytes written. An answer other than `202 Accepted` is a
    /// `RuntimeException`; an answer that is not HTTP/1.1, or that
    /// closes the connection, closes the socket.
    fn send(&self, message: &dyn MessageInterface) -> Result<usize, Thrown> {
        let message_encoder = self.get_message_encoder();
        let raw_message = message_encoder.encode(message)?;

        let mut request = vec![
            format!("POST {} HTTP/1.1", self.path),
            format!("Host: {}:{}", self.host, self.port),
            format!("Content-Length: {}", raw_message.len()),
            "Content-Type: application/json".to_owned(),
            "Connection: Keep-Alive".to_owned(),
            "Accept: */*".to_owned(),
        ];
        if let Some(authentication) = self.authentication() {
            request.push(format!(
                "Authorization: Basic {}",
                STANDARD.encode(authentication)
            ));
        }
        if message_encoder.is_compressed() {
            request.push("Content-Encoding: gzip".to_owned());
        }
        request.push(String::new()); // blank line to separate headers from body
        let mut request = request.join("\r\n").into_bytes();
        request.extend_from_slice(b"\r\n");
        request.extend_from_slice(&raw_message);

        let mut client = lock(&self.socket_client);
        let byte_count = client.write(&request)?;
        let headers = Self::read_response_headers(&mut **client)?;

        // if we don't have a HTTP/1.1 connection, or the server decided to close the connection
        // we should do so as well. next read/write-attempt will open a new socket in this case.
        if !headers.starts_with(b"HTTP/1.1") || matches(br"!Connection:\s*Close!i", &headers) {
            client.close();
        }
        drop(client);

        if !matches(br"!^HTTP/1.\d 202 Accepted!i", &headers) {
            let trimmed = trim(&headers);
            return Err(Thrown::new(
                "RuntimeException",
                format!(
                    "Graylog-Server didn't answer properly, expected 'HTTP/1.x 202 Accepted', response is '{}'",
                    String::from_utf8_lossy(trimmed)
                ),
                0,
            ));
        }
        Ok(byte_count)
    }
}
