//! `PushoverHandler`: sends records as Pushover notifications, one HTTP
//! post per user.
//!
//! PHP keeps the current user in a property while it writes; here the
//! user goes to `buildContent()` as an argument.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/PushoverHandler.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, ops, url};

use super::abstract_processing_handler::AbstractProcessingHandler;
use super::socket::{SharedSocketTransport, StdTransport};
use super::socket_handler::socket_subclass;
use super::{AbstractHandler, SocketHandler, SocketHandlerOptions};
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, shared, utils};

/// `$parameterNames`: the context and extra keys that go to the API.
const PARAMETER_NAMES: [&str; 13] = [
    "token",
    "user",
    "message",
    "device",
    "title",
    "url",
    "url_title",
    "priority",
    "timestamp",
    "sound",
    "retry",
    "expire",
    "callback",
];

/// `$sounds`: the sounds the API supports.
const SOUNDS: [&str; 22] = [
    "pushover",
    "bike",
    "bugle",
    "cashregister",
    "classical",
    "cosmic",
    "falling",
    "gamelan",
    "incoming",
    "intermission",
    "magic",
    "mechanical",
    "pianobar",
    "siren",
    "spacealarm",
    "tugboat",
    "alien",
    "climb",
    "persistent",
    "echo",
    "updown",
    "none",
];

/// The constructor arguments after `$token` and `$users`, with PHP's
/// defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct PushoverOptions {
    /// `$title`: the host name when `None`.
    pub title: Option<String>,
    /// `$useSSL`: true.
    pub use_ssl: bool,
    /// `$highPriorityLevel`: critical.
    pub high_priority_level: LevelSpec,
    /// `$emergencyLevel`: emergency.
    pub emergency_level: LevelSpec,
    /// `$retry`: 30 seconds.
    pub retry: i64,
    /// `$expire`: 25200 seconds.
    pub expire: i64,
    /// `$level` (critical here), `$bubble` and the `SocketHandler`
    /// arguments.
    pub socket: SocketHandlerOptions,
}

impl Default for PushoverOptions {
    fn default() -> Self {
        Self {
            title: None,
            use_ssl: true,
            high_priority_level: LevelSpec::Level(Level::Critical),
            emergency_level: LevelSpec::Level(Level::Emergency),
            retry: 30,
            expire: 25200,
            socket: SocketHandlerOptions {
                level: LevelSpec::Level(Level::Critical),
                ..SocketHandlerOptions::default()
            },
        }
    }
}

/// The settings a caller can change.
#[derive(Debug)]
struct Settings {
    high_priority_level: Level,
    emergency_level: Level,
    use_formatted_message: bool,
}

/// `PushoverHandler`: sends records as Pushover notifications, one HTTP post
/// per user.
#[derive(Debug)]
pub struct PushoverHandler {
    socket: SocketHandler,
    token: String,
    users: Vec<String>,
    title: String,
    retry: i64,
    expire: i64,
    settings: Mutex<Settings>,
}

impl PushoverHandler {
    /// `new PushoverHandler($token, $users, ...)`. PHP's `$users` is a
    /// user or a list of users.
    pub fn new(token: &str, users: &[&str], options: PushoverOptions) -> Result<Self, Thrown> {
        Self::with_transport(token, users, options, shared(StdTransport))
    }

    /// [`Self::new`] with the transport that opens the socket.
    pub fn with_transport(
        token: &str,
        users: &[&str],
        options: PushoverOptions,
        transport: SharedSocketTransport,
    ) -> Result<Self, Thrown> {
        let connection_string = if options.use_ssl {
            "ssl://api.pushover.net:443"
        } else {
            "api.pushover.net:80"
        };
        let socket = SocketHandler::with_transport(connection_string, options.socket, transport)?;
        Ok(Self {
            socket,
            token: token.to_owned(),
            users: users.iter().map(|&user| user.to_owned()).collect(),
            title: options
                .title
                .unwrap_or_else(|| gethostname::gethostname().to_string_lossy().into_owned()),
            retry: options.retry,
            expire: options.expire,
            settings: Mutex::new(Settings {
                high_priority_level: options.high_priority_level.to_level()?,
                emergency_level: options.emergency_level.to_level()?,
                use_formatted_message: false,
            }),
        })
    }

    /// `setHighPriorityLevel($level)`.
    pub fn set_high_priority_level(&self, level: impl Into<LevelSpec>) -> Result<&Self, Thrown> {
        lock(&self.settings).high_priority_level = level.into().to_level()?;
        Ok(self)
    }

    /// `setEmergencyLevel($level)`.
    pub fn set_emergency_level(&self, level: impl Into<LevelSpec>) -> Result<&Self, Thrown> {
        lock(&self.settings).emergency_level = level.into().to_level()?;
        Ok(self)
    }

    /// `useFormattedMessage($useFormattedMessage)`: send the formatted
    /// record instead of the message.
    pub fn use_formatted_message(&self, use_formatted_message: bool) -> &Self {
        lock(&self.settings).use_formatted_message = use_formatted_message;
        self
    }

    /// `buildContent($record)` for `user`.
    fn build_content(&self, record: &LogRecord, user: &str) -> Result<Vec<u8>, Thrown> {
        let (high_priority_level, emergency_level, use_formatted_message) = {
            let settings = lock(&self.settings);
            (
                settings.high_priority_level,
                settings.emergency_level,
                settings.use_formatted_message,
            )
        };
        // Pushover has a limit of 512 characters on title and message combined.
        let max_message_length = 512usize.saturating_sub(self.title.len());
        let message = if use_formatted_message {
            ops::to_string(&record.formatted)?.as_bytes().to_vec()
        } else {
            record.message.as_bytes().to_vec()
        };
        let message = utils::substr(&message, 0, Some(max_message_length));
        let mut data_array = PhpArray::new();
        data_array.insert("token", self.token.as_str().into());
        data_array.insert("user", user.into());
        data_array.insert("message", Value::String(PhpString::from(message)));
        data_array.insert("title", self.title.as_str().into());
        data_array.insert("timestamp", record.datetime.date().get_timestamp().into());
        if record.level.value() >= emergency_level.value() {
            data_array.insert("priority", 2.into());
            data_array.insert("retry", self.retry.into());
            data_array.insert("expire", self.expire.into());
        } else if record.level.value() >= high_priority_level.value() {
            data_array.insert("priority", 1.into());
        }
        // First determine the available parameters
        let context = intersect_parameters(&record.context);
        let extra = intersect_parameters(&record.extra);
        // Least important info should be merged with subsequent info
        let mut data_array = utils::array_merge(&utils::array_merge(&extra, &context), &data_array);
        // Only pass sounds that are supported by the API
        let sound = Key::from("sound");
        if let Some(value) = data_array.get(&sound) {
            let supported = matches!(
                value,
                Value::String(name) if SOUNDS.iter().any(|known| known.as_bytes() == name.as_bytes())
            );
            if !supported {
                data_array.remove(&sound);
            }
        }
        Ok(url::http_build_query(&data_array, b"&").unwrap_or_default())
    }
}

/// `array_intersect_key($array, $this->parameterNames)`.
fn intersect_parameters(array: &PhpArray) -> PhpArray {
    let mut result = PhpArray::new();
    for (key, value) in array.iter() {
        if let Key::Str(name) = key
            && PARAMETER_NAMES
                .iter()
                .any(|parameter| parameter.as_bytes() == name.as_bytes())
        {
            result.insert(key.clone(), value.clone());
        }
    }
    result
}

/// `buildHeader($content)`.
fn build_header(content: &[u8]) -> String {
    format!(
        "POST /1/messages.json HTTP/1.1\r\nHost: api.pushover.net\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n",
        content.len()
    )
}

impl AbstractProcessingHandler for PushoverHandler {
    fn base(&self) -> &AbstractHandler {
        self.socket.handler()
    }

    /// `write($record)`: for each user, `generateDataStream()` (the
    /// header and the form data), then `closeSocket()`.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        for user in &self.users {
            let content = self.build_content(&record, user)?;
            let mut data = build_header(&content).into_bytes();
            data.extend_from_slice(&content);
            self.socket.write_data(&data)?;
            self.socket.close_socket();
        }
        Ok(())
    }
}

socket_subclass!(PushoverHandler);
