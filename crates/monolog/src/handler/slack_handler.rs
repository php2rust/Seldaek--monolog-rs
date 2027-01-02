//! `SlackHandler`: posts records to a Slack channel with the
//! `chat.postMessage` Web API over HTTPS.
//!
//! PHP throws `MissingExtensionException` without the openssl
//! extension; rustls is always there, so that error cannot happen.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/SlackHandler.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, url};

use super::abstract_processing_handler::AbstractProcessingHandler;
use super::slack::SlackRecord;
use super::socket::{SharedSocketTransport, StdTransport};
use super::socket_handler::socket_subclass;
use super::{AbstractHandler, SocketHandler, SocketHandlerOptions};
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, shared, utils};

/// The constructor arguments after `$token` and `$channel`, with PHP's
/// defaults.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "PHP's constructor takes these switches"
)]
pub struct SlackOptions {
    /// `$username`: none.
    pub username: Option<String>,
    /// `$useAttachment`: true.
    pub use_attachment: bool,
    /// `$iconEmoji`: none.
    pub icon_emoji: Option<String>,
    /// `$useShortAttachment`: false.
    pub use_short_attachment: bool,
    /// `$includeContextAndExtra`: false.
    pub include_context_and_extra: bool,
    /// `$excludeFields`: none.
    pub exclude_fields: Vec<String>,
    /// `$level` (critical here), `$bubble` and the `SocketHandler`
    /// arguments.
    pub socket: SocketHandlerOptions,
}

impl Default for SlackOptions {
    fn default() -> Self {
        Self {
            username: None,
            use_attachment: true,
            icon_emoji: None,
            use_short_attachment: false,
            include_context_and_extra: false,
            exclude_fields: Vec::new(),
            socket: SocketHandlerOptions {
                level: LevelSpec::Level(Level::Critical),
                ..SocketHandlerOptions::default()
            },
        }
    }
}

impl SlackOptions {
    /// The `SlackRecord` of these options.
    pub fn slack_record(&self, channel: Option<&str>) -> SlackRecord {
        let exclude_fields: Vec<&str> = self.exclude_fields.iter().map(String::as_str).collect();
        let mut slack_record = SlackRecord::default();
        slack_record
            .set_channel(channel)
            .set_username(self.username.as_deref())
            .use_attachment(self.use_attachment)
            .set_user_icon(self.icon_emoji.as_deref())
            .use_short_attachment(self.use_short_attachment)
            .include_context_and_extra(self.include_context_and_extra)
            .exclude_fields(&exclude_fields);
        slack_record
    }
}

/// `SlackHandler`: posts records to a Slack channel with the `chat.postMessage`
/// Web API over HTTPS.
#[derive(Debug)]
pub struct SlackHandler {
    socket: SocketHandler,
    token: String,
    slack_record: Mutex<SlackRecord>,
}

impl SlackHandler {
    /// `new SlackHandler($token, $channel, ...)`.
    pub fn new(token: &str, channel: &str, options: SlackOptions) -> Result<Self, Thrown> {
        Self::with_transport(token, channel, options, shared(StdTransport))
    }

    /// [`Self::new`] with the transport that opens the socket.
    pub fn with_transport(
        token: &str,
        channel: &str,
        options: SlackOptions,
        transport: SharedSocketTransport,
    ) -> Result<Self, Thrown> {
        let slack_record = options.slack_record(Some(channel));
        Ok(Self {
            socket: SocketHandler::with_transport(
                "ssl://slack.com:443",
                options.socket,
                transport,
            )?,
            token: token.to_owned(),
            slack_record: Mutex::new(slack_record),
        })
    }

    /// `getSlackRecord()`: a copy of the current settings.
    pub fn get_slack_record(&self) -> SlackRecord {
        lock(&self.slack_record).clone()
    }

    /// `getToken()`.
    pub fn get_token(&self) -> &str {
        &self.token
    }

    /// `setChannel($channel)`.
    pub fn set_channel(&self, channel: &str) -> &Self {
        lock(&self.slack_record).set_channel(Some(channel));
        self
    }

    /// `setUsername($username)`.
    pub fn set_username(&self, username: &str) -> &Self {
        lock(&self.slack_record).set_username(Some(username));
        self
    }

    /// `useAttachment($useAttachment)`.
    pub fn use_attachment(&self, use_attachment: bool) -> &Self {
        lock(&self.slack_record).use_attachment(use_attachment);
        self
    }

    /// `setIconEmoji($iconEmoji)`.
    pub fn set_icon_emoji(&self, icon_emoji: &str) -> &Self {
        lock(&self.slack_record).set_user_icon(Some(icon_emoji));
        self
    }

    /// `useShortAttachment($useShortAttachment)`.
    pub fn use_short_attachment(&self, use_short_attachment: bool) -> &Self {
        lock(&self.slack_record).use_short_attachment(use_short_attachment);
        self
    }

    /// `includeContextAndExtra($includeContextAndExtra)`.
    pub fn include_context_and_extra(&self, include: bool) -> &Self {
        lock(&self.slack_record).include_context_and_extra(include);
        self
    }

    /// `excludeFields($excludeFields)`.
    pub fn exclude_fields(&self, exclude_fields: &[&str]) -> &Self {
        lock(&self.slack_record).exclude_fields(exclude_fields);
        self
    }

    /// `prepareContentData($record)`: the Slack payload with the token;
    /// attachments as JSON.
    fn prepare_content_data(&self, record: &LogRecord) -> Result<PhpArray, Thrown> {
        let slack_record = self.get_slack_record();
        prepare_content_data(&slack_record, record, Some(&self.token))
    }
}

/// `prepareContentData($record)` of a Slack payload: `token` when given,
/// and the attachments as JSON when there are any.
pub fn prepare_content_data(
    slack_record: &SlackRecord,
    record: &LogRecord,
    token: Option<&str>,
) -> Result<PhpArray, Thrown> {
    let mut data_array = slack_record.get_slack_data(record)?;
    if let Some(token) = token {
        data_array.insert("token", token.into());
    }
    let attachments = Key::from("attachments");
    if let Some(Value::Array(list)) = data_array.get(&attachments)
        && !list.is_empty()
    {
        let json = utils::json_encode(&Value::Array(list.clone()), None, false)?;
        data_array.insert(attachments, json.as_str().into());
    }
    Ok(data_array)
}

/// `buildHeader($content)`.
fn build_header(content: &[u8]) -> String {
    format!(
        "POST /api/chat.postMessage HTTP/1.1\r\nHost: slack.com\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n",
        content.len()
    )
}

impl AbstractProcessingHandler for SlackHandler {
    fn base(&self) -> &AbstractHandler {
        self.socket.handler()
    }

    /// `setFormatter($formatter)`: also the `SlackRecord`'s.
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        self.socket.handler().set_formatter(formatter.clone());
        lock(&self.slack_record).set_formatter(Some(formatter));
        Ok(())
    }

    /// `getFormatter()`: also given to the `SlackRecord`.
    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        let formatter = self
            .socket
            .handler()
            .get_formatter(|| self.get_default_formatter())?;
        lock(&self.slack_record).set_formatter(Some(formatter.clone()));
        Ok(formatter)
    }

    /// `write($record)`: `generateDataStream()` (the header and the form
    /// data), then `finalizeWrite()`: read the answer, close the socket.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let content =
            url::http_build_query(&self.prepare_content_data(&record)?, b"&").unwrap_or_default();
        let mut data = build_header(&content).into_bytes();
        data.extend_from_slice(&content);
        self.socket.write_data(&data)?;
        let _ = self.socket.read_resource(2048);
        self.socket.close_socket();
        Ok(())
    }
}

socket_subclass!(SlackHandler);
