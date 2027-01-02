//! `PhpConsole\Connector`: the PHP Console server. It detects the client
//! (the browser extension), collects messages, and sends them in a
//! response header, or keeps them in a postpone storage when they do not
//! fit.
//!
//! PHP keeps one connector per process (`getInstance()`); here
//! [`Connector::new`] makes one for an [`Environment`], and
//! [`Connector::get_instance`] keeps a process-wide one, made for PHP's
//! command line unless [`Connector::set_instance`] gave one. PHP's
//! shutdown function is a call to [`Connector::on_shut_down`] when the
//! request ends. Where PHP answers a postponed response request and
//! `exit`s, the connector answers it and disables itself; the server then
//! ends the request ([`Connector::has_answered_request`]). PHP's output
//! buffering is the server's concern.
//!
//! The server encoding converts with `encoding_rs`, which knows the
//! WHATWG encoding labels; an unknown encoding leaves the text unchanged,
//! as a failed `mb_convert_encoding()` does.
//!
//! Also the data objects of this file: `Client`, `ClientAuth`,
//! `ServerAuthStatus`, `Response`, `PostponedResponse` and the messages.
//!
//! Upstream: php-console/php-console src/PhpConsole/Connector.php

use std::cell::RefCell;
use std::fs;
#[expect(
    clippy::disallowed_types,
    reason = "PHP objects are handles: the connector, its dispatchers and the caller share them"
)]
use std::sync::Arc;
use std::sync::{Mutex, MutexGuard, Weak};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use encoding_rs::Encoding;
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::json::{self, JSON_UNESCAPED_UNICODE};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};

use crate::auth::Auth;
use crate::dispatcher::{Debug, Errors};
use crate::dumper::Dumper;
use crate::environment::{CliEnvironment, Environment};
use crate::php::{len, text};
use crate::storage::{Session, SharedStorage};

/// `Connector::SERVER_PROTOCOL`: the version of the protocol that the extension
/// must know.
pub const SERVER_PROTOCOL: i64 = 5;
/// `Connector::SERVER_COOKIE`: the cookie that tells the extension that the
/// server has PHP Console.
pub const SERVER_COOKIE: &str = "php-console-server";
/// `Connector::CLIENT_INFO_COOKIE`: the cookie that the extension sends.
pub const CLIENT_INFO_COOKIE: &str = "php-console-client";
/// `Connector::CLIENT_ENCODING`.
pub const CLIENT_ENCODING: &str = "UTF-8";
/// `Connector::HEADER_NAME`: the response header with the messages.
pub const HEADER_NAME: &str = "PHP-Console";
/// `Connector::POSTPONE_HEADER_NAME`: the response header that announces a
/// postponed response.
pub const POSTPONE_HEADER_NAME: &str = "PHP-Console-Postpone";
/// `Connector::POST_VAR_NAME`: the request field that asks for a postponed
/// response.
pub const POST_VAR_NAME: &str = "__PHP_Console";
/// `Connector::POSTPONE_REQUESTS_LIMIT`.
pub const POSTPONE_REQUESTS_LIMIT: i64 = 10;
/// `Connector::PHP_HEADERS_SIZE`: maximum PHP response headers size.
pub const PHP_HEADERS_SIZE: i64 = 1000;
/// `Connector::CLIENT_HEADERS_LIMIT`: the largest size in bytes of the response
/// headers; a larger response is postponed.
pub const CLIENT_HEADERS_LIMIT: i64 = 200_000;

/// A connector, shared as PHP shares the object.
#[expect(clippy::disallowed_types, reason = "see the import")]
pub type SharedConnector = Arc<Connector>;
/// The request, shared by the connector and its storages.
#[expect(clippy::disallowed_types, reason = "see the import")]
pub type SharedEnvironment = Arc<dyn Environment>;
/// A dumper, shared by the connector and its dispatchers.
#[expect(clippy::disallowed_types, reason = "see the import")]
pub type SharedDumper = Arc<Mutex<Dumper>>;

/// `ClientAuth`: the client's public key and token.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClientAuth {
    /// `publicKey`.
    pub public_key: Option<String>,
    /// `token`.
    pub token: Option<String>,
}

/// `ServerAuthStatus`: the answer of the server to the authorization of a
/// client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAuthStatus {
    /// `publicKey`.
    pub public_key: String,
    /// `isSuccess`.
    pub is_success: bool,
}

impl ServerAuthStatus {
    fn to_value(&self) -> Value {
        let mut object = PhpArray::new();
        object.insert("publicKey", self.public_key.as_str().into());
        object.insert("isSuccess", Value::Bool(self.is_success));
        Value::Array(object)
    }
}

/// `TraceCall`: one call of a message's trace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TraceCall {
    /// `file`.
    pub file: Option<String>,
    /// `line`.
    pub line: Option<i64>,
    /// `call`: `Class->method(args)`.
    pub call: String,
}

impl TraceCall {
    fn to_value(&self) -> Value {
        let mut object = PhpArray::new();
        object.insert("file", optional_text(self.file.as_deref()));
        object.insert("line", self.line.map_or(Value::Null, Value::Int));
        object.insert("call", self.call.as_str().into());
        Value::Array(object)
    }
}

/// `DebugMessage`: what a debug call sends.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DebugMessage {
    /// `data`: the dumped data.
    pub data: Value,
    /// `file`.
    pub file: Option<String>,
    /// `line`.
    pub line: Option<i64>,
    /// `trace`.
    pub trace: Option<Vec<TraceCall>>,
    /// `tags`.
    pub tags: Option<Vec<String>>,
}

/// `ErrorMessage`: what an error or an exception sends.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ErrorMessage {
    /// `data`: the dumped error text.
    pub data: Value,
    /// `file`.
    pub file: Option<String>,
    /// `line`.
    pub line: Option<i64>,
    /// `trace`.
    pub trace: Option<Vec<TraceCall>>,
    /// `code`.
    pub code: Value,
    /// `class`: the error type or exception class.
    pub class: String,
}

/// `Message`: what the connector sends to the client.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// `DebugMessage`.
    Debug(DebugMessage),
    /// `ErrorMessage`.
    Error(ErrorMessage),
}

impl Message {
    /// The message as PHP's `json_encode()` sees the object: its public
    /// properties in declaration order.
    pub fn to_value(&self) -> Value {
        let mut object = PhpArray::new();
        let (kind, data, file, line, trace) = match self {
            Self::Debug(message) => (
                "debug",
                &message.data,
                &message.file,
                message.line,
                &message.trace,
            ),
            Self::Error(message) => (
                "error",
                &message.data,
                &message.file,
                message.line,
                &message.trace,
            ),
        };
        object.insert("type", kind.into());
        object.insert("data", data.clone());
        object.insert("file", optional_text(file.as_deref()));
        object.insert("line", line.map_or(Value::Null, Value::Int));
        object.insert(
            "trace",
            trace.as_ref().map_or(Value::Null, |trace| {
                Value::Array(PhpArray::list(trace.iter().map(TraceCall::to_value)))
            }),
        );
        match self {
            Self::Debug(message) => object.insert(
                "tags",
                message.tags.as_ref().map_or(Value::Null, |tags| {
                    Value::Array(PhpArray::list(tags.iter().map(|tag| tag.as_str().into())))
                }),
            ),
            Self::Error(message) => {
                object.insert("code", message.code.clone());
                object.insert("class", message.class.as_str().into());
            }
        }
        Value::Array(object)
    }
}

fn optional_text(text: Option<&str>) -> Value {
    text.map_or(Value::Null, Value::from)
}

/// `Client`: what the client cookie tells.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Client {
    auth: Option<ClientAuth>,
}

/// The connector's state, which PHP keeps in properties.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the flags are the PHP class's boolean properties"
)]
struct State {
    dumper: Option<SharedDumper>,
    debug_dispatcher: Option<SharedDebug>,
    errors_dispatcher: Option<SharedErrors>,
    server_encoding: String,
    sources_base_path: Option<String>,
    headers_limit: i64,
    client: Option<Client>,
    auth: Option<Auth>,
    messages: Vec<Message>,
    postpone_response_id: String,
    is_ssl_only_mode: bool,
    is_active_client: bool,
    is_authorized: bool,
    is_eval_listener_started: bool,
    registered_shut_downs: i64,
    answered_request: bool,
}

/// A debug dispatcher, shared as PHP shares the object.
#[expect(clippy::disallowed_types, reason = "see the import")]
pub type SharedDebug = Arc<Debug>;
/// An errors dispatcher, shared as PHP shares the object.
#[expect(clippy::disallowed_types, reason = "see the import")]
pub type SharedErrors = Arc<Errors>;

/// `Connector`: the PHP Console server. It detects the client (the browser
/// extension), collects messages, and sends them in a response header, or keeps
/// them in a postpone storage when they do not fit.
#[derive(Debug)]
pub struct Connector {
    me: Weak<Self>,
    environment: SharedEnvironment,
    state: Mutex<State>,
}

// A PHP static lives for one request, so these are thread-local: a server
// that handles a request on one thread gives each visitor a connector of
// their own.
thread_local! {
    /// `Connector::$instance`.
    static INSTANCE: RefCell<Option<SharedConnector>> = const { RefCell::new(None) };
    /// `Connector::$postponeStorage`.
    static POSTPONE_STORAGE: RefCell<Option<SharedStorage>> = const { RefCell::new(None) };
}

/// Locks a mutex.
#[expect(
    clippy::expect_used,
    reason = "guide #handling-poison: a poisoned lock propagates the other thread's panic"
)]
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .expect("a thread panicked while it held a php-console lock")
}

/// A PHP `\Exception` with `message`.
pub fn exception(message: impl Into<PhpString>) -> Thrown {
    Thrown::new("Exception", message, 0)
}

impl Connector {
    /// `new Connector()` for the request of `environment`.
    pub fn new(environment: SharedEnvironment) -> Result<SharedConnector, Thrown> {
        #[expect(clippy::disallowed_types, reason = "see the import")]
        let connector = Arc::new_cyclic(|me| Self {
            me: me.clone(),
            environment,
            state: Mutex::new(State {
                dumper: None,
                debug_dispatcher: None,
                errors_dispatcher: None,
                server_encoding: CLIENT_ENCODING.to_owned(),
                sources_base_path: None,
                headers_limit: 0,
                client: None,
                auth: None,
                messages: Vec::new(),
                postpone_response_id: String::new(),
                is_ssl_only_mode: false,
                is_active_client: false,
                is_authorized: false,
                is_eval_listener_started: false,
                registered_shut_downs: 0,
                answered_request: false,
            }),
        });
        connector.init_connection()?;
        connector.set_server_encoding(CLIENT_ENCODING);
        Ok(connector)
    }

    /// `getInstance()`: the connector of the thread.
    pub fn get_instance() -> Result<SharedConnector, Thrown> {
        if let Some(connector) = INSTANCE.with_borrow(Clone::clone) {
            return Ok(connector);
        }
        #[expect(clippy::disallowed_types, reason = "see the import")]
        let connector = Self::new(Arc::new(CliEnvironment::default()))?;
        INSTANCE.set(Some(connector.clone()));
        Ok(connector)
    }

    /// Makes `connector` the one `getInstance()` gives.
    pub fn set_instance(connector: Option<SharedConnector>) {
        INSTANCE.set(connector);
    }

    /// `setPostponeStorage($storage)`: where responses that do not fit in
    /// the headers wait for the client.
    pub fn set_postpone_storage(storage: SharedStorage) -> Result<(), Thrown> {
        if INSTANCE.with_borrow(Option::is_some) {
            return Err(exception(
                "PhpConsole\\Connector::setPostponeStorage can be called only before PhpConsole\\Connector::getInstance()",
            ));
        }
        POSTPONE_STORAGE.set(Some(storage));
        Ok(())
    }

    /// `getPostponeStorage()`: the session by default.
    fn get_postpone_storage(&self) -> SharedStorage {
        POSTPONE_STORAGE.with_borrow_mut(|storage| {
            storage
                .get_or_insert_with(|| {
                    #[expect(clippy::disallowed_types, reason = "see the import")]
                    let session: SharedStorage = Arc::new(Session::new(
                        "__PHP_Console_postponed",
                        self.environment.clone(),
                    ));
                    session
                })
                .clone()
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// The request this connector answers.
    pub fn environment(&self) -> &SharedEnvironment {
        &self.environment
    }

    /// `isCliMode()`.
    fn is_cli_mode(&self) -> bool {
        self.environment.is_cli()
    }

    /// `initConnection()`.
    fn init_connection(&self) -> Result<(), Thrown> {
        if self.is_cli_mode() {
            return Ok(());
        }
        self.init_server_cookie()?;
        let client = self.init_client()?;
        if client.is_some() {
            {
                let mut state = self.state();
                state.client = client;
                state.is_active_client = true;
            }
            self.register_flush_on_shut_down();
            let is_nginx = self
                .environment
                .server("SERVER_SOFTWARE")
                .is_some_and(|software| {
                    software
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .contains("nginx")
                });
            self.set_headers_limit(if is_nginx { 4096 } else { 8192 })?;
            if self.listen_get_postponed_response()? {
                return Ok(());
            }
            let id = self.set_postpone_header()?;
            self.state().postpone_response_id = id;
        }
        Ok(())
    }

    /// `initClient()`: the client of the client cookie.
    fn init_client(&self) -> Result<Option<Client>, Thrown> {
        let Some(cookie) = self.environment.cookie(CLIENT_INFO_COOKIE) else {
            return Ok(None);
        };
        let client_data = STANDARD
            .decode(cookie.as_bytes())
            .ok()
            .and_then(|decoded| json::decode_assoc(&decoded, 512, false).ok());
        let client_data = match client_data {
            Some(Value::Array(data)) if !data.is_empty() => data,
            _ => {
                return Err(exception(format!(
                    "Wrong format of response cookie data: {}",
                    cookie.to_string_lossy()
                )));
            }
        };
        let auth = match client_data.get(&Key::from("auth")) {
            None | Some(Value::Null) => None,
            Some(Value::Array(auth)) => Some(ClientAuth {
                public_key: string_entry(auth, "publicKey"),
                token: string_entry(auth, "token"),
            }),
            Some(other) => {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "PhpConsole\\DataObject::__construct(): Argument #1 ($properties) must be of type array, {} given",
                        other.debug_type()
                    ),
                    0,
                ));
            }
        };
        Ok(Some(Client { auth }))
    }

    /// `initServerCookie()`.
    fn init_server_cookie(&self) -> Result<(), Thrown> {
        let current = self.environment.cookie(SERVER_COOKIE);
        let is_current = current.is_some_and(|cookie| {
            loose_equals(&Value::String(cookie), &Value::Int(SERVER_PROTOCOL))
        });
        if !is_current
            && !self
                .environment
                .set_cookie(SERVER_COOKIE, &SERVER_PROTOCOL.to_string(), "/")
        {
            return Err(exception("Unable to set PHP Console server cookie"));
        }
        Ok(())
    }

    /// `isActiveClient()`: whether a PHP Console client is connected.
    pub fn is_active_client(&self) -> bool {
        self.state().is_active_client
    }

    /// `disable()`: sends nothing to the client.
    pub fn disable(&self) {
        self.state().is_active_client = false;
    }

    /// `isAuthorized()`.
    pub fn is_authorized(&self) -> bool {
        self.state().is_authorized
    }

    /// `setAllowedIpMasks($ipMasks)`: masks like `192.168.*.*`; a client
    /// from another address is disabled.
    pub fn set_allowed_ip_masks(&self, ip_masks: &[&str]) {
        if self.is_active_client() {
            if let Some(ip) = self.environment.server("REMOTE_ADDR") {
                let ip = ip.to_string_lossy();
                for ip_mask in ip_masks {
                    if ip_mask_matches(ip_mask, &ip) {
                        return;
                    }
                }
            }
            self.disable();
        }
    }

    /// `getDumper()`.
    pub fn get_dumper(&self) -> SharedDumper {
        self.state()
            .dumper
            .get_or_insert_with(|| {
                #[expect(clippy::disallowed_types, reason = "see the import")]
                let dumper = Arc::new(Mutex::new(Dumper::default()));
                dumper
            })
            .clone()
    }

    /// `setErrorsDispatcher($dispatcher)`.
    pub fn set_errors_dispatcher(&self, dispatcher: SharedErrors) {
        self.state().errors_dispatcher = Some(dispatcher);
    }

    /// `getErrorsDispatcher()`.
    pub fn get_errors_dispatcher(&self) -> SharedErrors {
        if let Some(dispatcher) = &self.state().errors_dispatcher {
            return dispatcher.clone();
        }
        #[expect(clippy::disallowed_types, reason = "see the import")]
        let dispatcher = Arc::new(Errors::new(self.me.clone(), self.get_dumper()));
        self.state().errors_dispatcher = Some(dispatcher.clone());
        dispatcher
    }

    /// `setDebugDispatcher($dispatcher)`.
    pub fn set_debug_dispatcher(&self, dispatcher: SharedDebug) {
        self.state().debug_dispatcher = Some(dispatcher);
    }

    /// `getDebugDispatcher()`.
    pub fn get_debug_dispatcher(&self) -> SharedDebug {
        if let Some(dispatcher) = &self.state().debug_dispatcher {
            return dispatcher.clone();
        }
        #[expect(clippy::disallowed_types, reason = "see the import")]
        let dispatcher = Arc::new(Debug::new(self.me.clone(), self.get_dumper()));
        self.state().debug_dispatcher = Some(dispatcher.clone());
        dispatcher
    }

    /// The handle dispatchers keep to their connector.
    pub fn handle(&self) -> Weak<Self> {
        self.me.clone()
    }

    /// `startEvalRequestsListener($exitOnEval, $flushDebugMessages)`.
    ///
    /// PHP then runs the PHP code that the client sends; Rust cannot run
    /// PHP code, so an eval request is checked (authorization and
    /// signature) and answered with nothing.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the check and the change are one step under the lock"
    )]
    pub fn start_eval_requests_listener(&self) -> Result<(), Thrown> {
        let mut state = self.state();
        let Some(auth) = state.auth.clone() else {
            return Err(exception(
                "Eval dispatcher is allowed only in password protected mode. See PhpConsole\\Connector::getInstance()->setPassword(...)",
            ));
        };
        if state.is_eval_listener_started {
            return Err(exception("Eval requests listener already started"));
        }
        state.is_eval_listener_started = true;
        if state.is_active_client && state.is_authorized {
            let post = self.environment.post();
            if let Some(Value::Array(request)) = nested(&post, &[POST_VAR_NAME, "eval"]) {
                let (Some(data), Some(signature)) = (
                    request.get(&Key::from("data")),
                    request.get(&Key::from("signature")),
                ) else {
                    return Err(exception("Wrong PHP Console eval request"));
                };
                let data = text(data);
                if Value::from(auth.get_signature(data.as_bytes())) != *signature {
                    return Err(exception("Wrong PHP Console eval request signature"));
                }
            }
        }
        Ok(())
    }

    /// `setSourcesBasePath($sourcesBasePath)`: the base path of the
    /// project's sources, stripped from paths in errors.
    pub fn set_sources_base_path(&self, sources_base_path: &str) -> Result<(), Thrown> {
        fs::canonicalize(sources_base_path).map_or_else(
            // PHP puts realpath()'s false into the message.
            |_| Err(exception("Path \"\" not found")),
            |path| {
                self.state().sources_base_path = Some(path.to_string_lossy().into_owned());
                Ok(())
            },
        )
    }

    /// The sources base path.
    pub fn sources_base_path(&self) -> Option<String> {
        self.state().sources_base_path.clone()
    }

    /// `setPassword($password, $publicKeyByIp)`: protects the connection
    /// by password.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the check and the change are one step under the lock"
    )]
    pub fn set_password(&self, password: &str, public_key_by_ip: bool) -> Result<(), Thrown> {
        let mut state = self.state();
        if state.auth.is_some() {
            return Err(exception("Password already defined"));
        }
        let password =
            convert_encoding(password.as_bytes(), &state.server_encoding, CLIENT_ENCODING);
        let auth = Auth::new(&password, public_key_by_ip, &*self.environment);
        if let Some(client) = &state.client {
            state.is_authorized = client
                .auth
                .as_ref()
                .is_some_and(|client_auth| auth.is_valid_auth(client_auth));
        }
        state.auth = Some(auth);
        Ok(())
    }

    /// `setHeadersLimit($bytes)`: the headers size limit of the web
    /// server.
    pub fn set_headers_limit(&self, bytes: i64) -> Result<(), Thrown> {
        if bytes < PHP_HEADERS_SIZE {
            return Err(exception(
                "Headers limit cannot be less then PhpConsole\\Connector::PHP_HEADERS_SIZE",
            ));
        }
        let bytes = bytes - PHP_HEADERS_SIZE;
        self.state().headers_limit = bytes.min(CLIENT_HEADERS_LIMIT);
        Ok(())
    }

    /// The headers size limit for the response data.
    pub fn headers_limit(&self) -> i64 {
        self.state().headers_limit
    }

    /// `setServerEncoding($encoding)`.
    pub fn set_server_encoding(&self, encoding: &str) {
        let encoding = if encoding == "utf8" || encoding == "utf-8" {
            CLIENT_ENCODING
        } else {
            encoding
        };
        encoding.clone_into(&mut self.state().server_encoding);
    }

    /// The server encoding.
    pub fn server_encoding(&self) -> String {
        self.state().server_encoding.clone()
    }

    /// `sendMessage($message)`.
    pub fn send_message(&self, message: Message) {
        let mut state = self.state();
        if state.is_active_client {
            state.messages.push(message);
        }
    }

    /// The messages to send.
    pub fn messages(&self) -> Vec<Message> {
        self.state().messages.clone()
    }

    /// `registerFlushOnShutDown()`: one more [`Connector::on_shut_down`]
    /// call to wait for.
    pub fn register_flush_on_shut_down(&self) {
        self.state().registered_shut_downs += 1;
    }

    /// `onShutDown()`: the end of the request. The last of the registered
    /// calls sends the response.
    pub fn on_shut_down(&self) -> Result<(), Thrown> {
        let last = {
            let mut state = self.state();
            state.registered_shut_downs -= 1;
            state.registered_shut_downs == 0
        };
        if last {
            self.proceed_response_package()?;
        }
        Ok(())
    }

    /// `enableSslOnlyMode()`: sends data only over SSL.
    pub fn enable_ssl_only_mode(&self) {
        self.state().is_ssl_only_mode = true;
    }

    /// Whether data goes only over SSL.
    pub fn is_ssl_only_mode(&self) -> bool {
        self.state().is_ssl_only_mode
    }

    /// Whether the eval requests listener runs.
    pub fn is_eval_listener_started(&self) -> bool {
        self.state().is_eval_listener_started
    }

    /// Whether the connector answered a postponed response request; PHP
    /// `exit`s there, so the server ends the request.
    pub fn has_answered_request(&self) -> bool {
        self.state().answered_request
    }

    /// `isSsl()`.
    fn is_ssl(&self) -> bool {
        self.environment
            .server("HTTPS")
            .is_some_and(|https| https.to_string_lossy().eq_ignore_ascii_case("on"))
            || self
                .environment
                .server("SERVER_PORT")
                .is_some_and(|port| loose_equals(&Value::String(port), &Value::Int(443)))
    }

    /// `proceedResponsePackage()`.
    fn proceed_response_package(&self) -> Result<(), Thrown> {
        if !self.is_active_client() {
            return Ok(());
        }
        let post = self.environment.post();
        let state = self.state();
        let mut response = PhpArray::new();
        let mut auth = Value::Null;
        let mut doc_root = Value::Null;
        let mut sources_base_path = Value::Null;
        let mut is_local = Value::Null;
        let mut is_eval_enabled = Value::Null;
        let mut messages = Vec::new();
        if !state.is_ssl_only_mode || self.is_ssl() {
            if let Some(server_auth) = &state.auth {
                let client_auth = state
                    .client
                    .as_ref()
                    .and_then(|client| client.auth.as_ref());
                auth = server_auth.get_server_auth_status(client_auth).to_value();
            }
            if state.auth.is_none() || state.is_authorized {
                let remote_addr = self.environment.server("REMOTE_ADDR");
                is_local = Value::Bool(remote_addr.is_some_and(|addr| {
                    addr.as_bytes() == b"127.0.0.1" || addr.as_bytes() == b"::1"
                }));
                doc_root = self
                    .environment
                    .server("DOCUMENT_ROOT")
                    .map_or(Value::Null, Value::String);
                sources_base_path = optional_text(state.sources_base_path.as_deref());
                is_eval_enabled = Value::Bool(state.is_eval_listener_started);
                messages = state.messages.iter().map(Message::to_value).collect();
            }
        }
        response.insert("protocol", Value::Int(SERVER_PROTOCOL));
        response.insert("auth", auth);
        response.insert("docRoot", doc_root);
        response.insert("sourcesBasePath", sources_base_path);
        response.insert(
            "getBackData",
            nested(&post, &[POST_VAR_NAME, "getBackData"])
                .cloned()
                .unwrap_or_default(),
        );
        response.insert("isLocal", is_local);
        response.insert("isSslOnlyMode", Value::Bool(state.is_ssl_only_mode));
        response.insert("isEvalEnabled", is_eval_enabled);
        response.insert("messages", Value::Array(PhpArray::list(messages)));
        let headers_limit = state.headers_limit;
        let postpone_response_id = state.postpone_response_id.clone();
        let server_encoding = state.server_encoding.clone();
        drop(state);

        let response_data = serialize_response(Value::Array(response), &server_encoding);
        if len(response_data.len()) > headers_limit
            || !self.set_header_data(&response_data, HEADER_NAME, false)?
        {
            self.get_postpone_storage()
                .push(&postpone_response_id, response_data.as_bytes())?;
        }
        Ok(())
    }

    /// `setPostponeHeader()`: tells the client where a postponed response
    /// will be.
    fn set_postpone_header(&self) -> Result<String, Thrown> {
        let mut id = String::new();
        for _ in 0..3 {
            id.push_str(&mt_rand()?.to_string());
        }
        let mut postponed = PhpArray::new();
        postponed.insert("protocol", Value::Int(SERVER_PROTOCOL));
        postponed.insert("isPostponed", Value::Bool(true));
        postponed.insert("id", id.as_str().into());
        let server_encoding = self.server_encoding();
        self.set_header_data(
            &serialize_response(Value::Array(postponed), &server_encoding),
            POSTPONE_HEADER_NAME,
            true,
        )?;
        Ok(id)
    }

    /// `setHeaderData($responseData, $headerName, $throwException)`.
    fn set_header_data(
        &self,
        response_data: &str,
        header_name: &str,
        throw_exception: bool,
    ) -> Result<bool, Thrown> {
        if let Some((file, line)) = self.environment.headers_sent() {
            if throw_exception {
                return Err(exception(format!(
                    "Unable to process response data, headers already sent in {file}:{line}. Try to use ob_start() and don't use flush()."
                )));
            }
            return Ok(false);
        }
        self.environment
            .header(&format!("{header_name}: {response_data}"));
        Ok(true)
    }

    /// `listenGetPostponedResponse()`: answers a request for a postponed
    /// response.
    fn listen_get_postponed_response(&self) -> Result<bool, Thrown> {
        let post = self.environment.post();
        let Some(key) = nested(&post, &[POST_VAR_NAME, "getPostponedResponse"]) else {
            return Ok(false);
        };
        self.environment.header(&format!(
            "Content-Type: application/json; charset={CLIENT_ENCODING}"
        ));
        let key = text(key).to_string_lossy().into_owned();
        let data = self.get_postpone_storage().pop(&key)?;
        self.environment
            .echo(data.as_ref().map_or(&[][..], PhpString::as_bytes));
        self.disable();
        self.state().answered_request = true;
        Ok(true)
    }
}

/// `$array[$keys[0]][$keys[1]]...` when every level is set and not null.
fn nested<'a>(array: &'a PhpArray, keys: &[&str]) -> Option<&'a Value> {
    let (first, rest) = keys.split_first()?;
    let value = array.get(&Key::from(*first))?;
    if rest.is_empty() {
        return (!matches!(value, Value::Null)).then_some(value);
    }
    match value {
        Value::Array(inner) => nested(inner, rest),
        _ => None,
    }
}

/// A string entry of a decoded JSON object.
fn string_entry(array: &PhpArray, key: &str) -> Option<String> {
    match array.get(&Key::from(key)) {
        Some(Value::String(text)) => Some(text.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// `preg_match('~^' . str_replace(['.', '*'], ['\.', '\w+'], $ipMask) .
/// '$~i', $ip)`.
fn ip_mask_matches(ip_mask: &str, ip: &str) -> bool {
    fn matches(mask: &[u8], ip: &[u8]) -> bool {
        match mask.split_first() {
            None => ip.is_empty(),
            Some((b'*', rest)) => (1..=ip.len())
                .take_while(|&count| {
                    ip[..count]
                        .iter()
                        .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                })
                .any(|count| matches(rest, &ip[count..])),
            Some((byte, rest)) => ip.split_first().is_some_and(|(first, ip_rest)| {
                first.eq_ignore_ascii_case(byte) && matches(rest, ip_rest)
            }),
        }
    }
    matches(ip_mask.as_bytes(), ip.as_bytes())
}

/// `mt_rand()`: a random int from 0 to 2^31 - 1.
fn mt_rand() -> Result<u32, Thrown> {
    let mut bytes = [0_u8; 4];
    getrandom::fill(&mut bytes).map_err(|error| exception(error.to_string()))?;
    Ok(u32::from_le_bytes(bytes) & 0x7fff_ffff)
}

/// `serializeResponse($response)`: JSON with unescaped Unicode, after the
/// strings are converted from the server encoding to UTF-8.
fn serialize_response(response: Value, server_encoding: &str) -> String {
    let response = if server_encoding == CLIENT_ENCODING {
        response
    } else {
        convert_value(response, CLIENT_ENCODING, server_encoding)
    };
    json::encode(&response, JSON_UNESCAPED_UNICODE, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

/// `convertArrayEncoding()`: every string of `value`.
fn convert_value(value: Value, to_encoding: &str, from_encoding: &str) -> Value {
    match value {
        Value::String(text) => {
            Value::String(convert_encoding(text.as_bytes(), to_encoding, from_encoding).into())
        }
        Value::Array(array) => {
            let mut converted = PhpArray::new();
            for (key, item) in array.iter() {
                converted.insert(
                    key.clone(),
                    convert_value(item.clone(), to_encoding, from_encoding),
                );
            }
            Value::Array(converted)
        }
        other => other,
    }
}

/// `convertEncoding($string, $toEncoding, $fromEncoding)`: an unknown
/// encoding, or text that does not convert, stays as it is.
pub fn convert_encoding(string: &[u8], to_encoding: &str, from_encoding: &str) -> Vec<u8> {
    if string.is_empty() || to_encoding == from_encoding {
        return string.to_vec();
    }
    let (Some(to), Some(from)) = (
        Encoding::for_label(to_encoding.as_bytes()),
        Encoding::for_label(from_encoding.as_bytes()),
    ) else {
        return string.to_vec();
    };
    let (text, _, had_errors) = from.decode(string);
    if had_errors {
        return string.to_vec();
    }
    let (encoded, _, had_errors) = to.encode(&text);
    if had_errors {
        return string.to_vec();
    }
    encoded.into_owned()
}
