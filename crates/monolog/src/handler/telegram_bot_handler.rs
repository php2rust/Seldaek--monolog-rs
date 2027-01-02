//! `TelegramBotHandler`: sends records to a Telegram channel with the
//! Bot API `sendMessage` method, cutting or splitting long messages
//! (and keeping HTML tags balanced).
//!
//! PHP throws `MissingExtensionException` without the curl extension;
//! the HTTP client is always there, so that error cannot happen. PHP's
//! protected `send()` is replaced through the [`CurlClient`].
//!
//! [`CurlClient`]: super::curl::CurlClient
//!
//! Upstream: monolog/monolog src/Monolog/Handler/TelegramBotHandler.php

use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, json, ops, url};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::curl::{self, CurlRequest, SharedCurlClient, UreqClient};
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, shared, utils};

/// `BOT_API`.
const BOT_API: &str = "https://api.telegram.org/bot";

/// `AVAILABLE_PARSE_MODES`.
const AVAILABLE_PARSE_MODES: [&str; 3] = [
    "HTML",
    "MarkdownV2",
    // legacy mode without underline and strikethrough, use MarkdownV2 instead
    "Markdown",
];

/// The constructor arguments after `$apiKey` and `$channel`, with PHP's
/// defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "PHP's constructor takes these switches"
)]
pub struct TelegramBotOptions {
    /// `$level`: debug.
    pub level: LevelSpec,
    /// `$bubble`: true.
    pub bubble: bool,
    /// `$parseMode`: none.
    pub parse_mode: Option<String>,
    /// `$disableWebPagePreview`: not sent.
    pub disable_web_page_preview: Option<bool>,
    /// `$disableNotification`: not sent.
    pub disable_notification: Option<bool>,
    /// `$splitLongMessages`: false (long messages are cut).
    pub split_long_messages: bool,
    /// `$delayBetweenMessages`: false.
    pub delay_between_messages: bool,
    /// `$topic`: none.
    pub topic: Option<i64>,
}

impl Default for TelegramBotOptions {
    fn default() -> Self {
        Self {
            level: LevelSpec::Level(Level::Debug),
            bubble: true,
            parse_mode: None,
            disable_web_page_preview: None,
            disable_notification: None,
            split_long_messages: false,
            delay_between_messages: false,
            topic: None,
        }
    }
}

/// The settings the setters change.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "PHP's properties")]
struct Settings {
    parse_mode: Option<String>,
    disable_web_page_preview: Option<bool>,
    disable_notification: Option<bool>,
    split_long_messages: bool,
    delay_between_messages: bool,
    topic: Option<i64>,
}

/// An open HTML tag: `['name' => ..., 'raw' => ...]`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OpenTag {
    name: Vec<u8>,
    raw: Vec<u8>,
}

/// `TelegramBotHandler`: sends records to a Telegram channel with the Bot API
/// `sendMessage` method, cutting or splitting long messages (and keeping HTML
/// tags balanced).
#[derive(Debug)]
pub struct TelegramBotHandler {
    base: AbstractHandler,
    api_key: String,
    channel: String,
    settings: Mutex<Settings>,
    client: SharedCurlClient,
}

impl TelegramBotHandler {
    /// `MAX_MESSAGE_LENGTH`.
    pub const MAX_MESSAGE_LENGTH: usize = 4096;

    /// `new TelegramBotHandler($apiKey, $channel, ...)`. An unknown parse
    /// mode is an `InvalidArgumentException`.
    pub fn new(api_key: &str, channel: &str, options: TelegramBotOptions) -> Result<Self, Thrown> {
        Self::with_client(api_key, channel, options, shared(UreqClient::default()))
    }

    /// [`Self::new`] with the client that sends the requests.
    pub fn with_client(
        api_key: &str,
        channel: &str,
        options: TelegramBotOptions,
        client: SharedCurlClient,
    ) -> Result<Self, Thrown> {
        validate_parse_mode(options.parse_mode.as_deref())?;
        Ok(Self {
            base: AbstractHandler::new(options.level, options.bubble)?,
            api_key: api_key.to_owned(),
            channel: channel.to_owned(),
            settings: Mutex::new(Settings {
                parse_mode: options.parse_mode,
                disable_web_page_preview: options.disable_web_page_preview,
                disable_notification: options.disable_notification,
                split_long_messages: options.split_long_messages,
                delay_between_messages: options.delay_between_messages,
                topic: options.topic,
            }),
            client,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `setParseMode($parseMode)`.
    pub fn set_parse_mode(&self, parse_mode: Option<&str>) -> Result<&Self, Thrown> {
        validate_parse_mode(parse_mode)?;
        lock(&self.settings).parse_mode = parse_mode.map(str::to_owned);
        Ok(self)
    }

    /// `disableWebPagePreview($disableWebPagePreview)`.
    pub fn disable_web_page_preview(&self, disable: Option<bool>) -> &Self {
        lock(&self.settings).disable_web_page_preview = disable;
        self
    }

    /// `disableNotification($disableNotification)`.
    pub fn disable_notification(&self, disable: Option<bool>) -> &Self {
        lock(&self.settings).disable_notification = disable;
        self
    }

    /// `splitLongMessages($splitLongMessages)`.
    pub fn split_long_messages(&self, split: bool) -> &Self {
        lock(&self.settings).split_long_messages = split;
        self
    }

    /// `delayBetweenMessages($delayBetweenMessages)`: one second between
    /// the parts of a split message.
    pub fn delay_between_messages(&self, delay: bool) -> &Self {
        lock(&self.settings).delay_between_messages = delay;
        self
    }

    /// `setTopic($topic)`.
    pub fn set_topic(&self, topic: Option<i64>) -> &Self {
        lock(&self.settings).topic = topic;
        self
    }

    /// `send($message)`: each part of the message, one request each.
    fn send(&self, message: &[u8]) -> Result<(), Thrown> {
        let delay = lock(&self.settings).delay_between_messages;
        for (key, part) in self.handle_message_length(message).iter().enumerate() {
            if delay && key > 0 {
                thread::sleep(Duration::from_secs(1));
            }
            self.send_curl(part)?;
        }
        Ok(())
    }

    /// `sendCurl($message)`: a message that is blank is not sent.
    fn send_curl(&self, message: &[u8]) -> Result<(), Thrown> {
        if message.trim_ascii().is_empty() {
            return Ok(());
        }
        let settings = lock(&self.settings).clone();
        let mut params = PhpArray::new();
        params.insert("text", Value::String(message.into()));
        params.insert("chat_id", self.channel.as_str().into());
        params.insert("parse_mode", optional(settings.parse_mode.as_deref()));
        params.insert(
            "disable_web_page_preview",
            settings
                .disable_web_page_preview
                .map_or(Value::Null, Value::Bool),
        );
        params.insert(
            "disable_notification",
            settings
                .disable_notification
                .map_or(Value::Null, Value::Bool),
        );
        if let Some(topic) = settings.topic {
            params.insert("message_thread_id", topic.into());
        }
        let request = CurlRequest {
            url: format!("{BOT_API}{}/SendMessage", self.api_key),
            headers: Vec::new(),
            post_fields: url::http_build_query(&params, b"&").unwrap_or_default(),
        };
        let response = curl::execute(self.client.as_ref(), &request, 5)?;
        Self::validate_api_response(response.as_deref())
    }

    /// `validateApiResponse($rawResult)` (protected in PHP): `None` is
    /// curl's false.
    pub fn validate_api_response(raw_result: Option<&[u8]>) -> Result<(), Thrown> {
        let api_error = |description: &str| {
            Thrown::new(
                "RuntimeException",
                format!("Telegram API error. Description: {description}"),
                0,
            )
        };
        let Some(raw_result) = raw_result else {
            return Err(api_error("No response"));
        };
        let Ok(Value::Array(result)) = json::decode_assoc(raw_result, 512, false) else {
            return Err(api_error("Unexpected non-JSON response"));
        };
        if result.get(&Key::from("ok")) != Some(&Value::Bool(true)) {
            let description = match result.get(&Key::from("description")) {
                None | Some(Value::Null) => "Unknown error".to_owned(),
                Some(value) => ops::to_string(value)?.to_string(),
            };
            return Err(api_error(&description));
        }
        Ok(())
    }

    /// `handleMessageLength($message)` (private in PHP): the parts to
    /// send. A long message is cut with a marker, or split when
    /// `splitLongMessages` is on; HTML tags stay balanced.
    pub fn handle_message_length(&self, message: &[u8]) -> Vec<Vec<u8>> {
        let (split_long_messages, html) = {
            let settings = lock(&self.settings);
            (
                settings.split_long_messages,
                settings.parse_mode.as_deref() == Some("HTML"),
            )
        };
        let truncated_marker = " (…truncated)".as_bytes();
        if !split_long_messages && message.len() > Self::MAX_MESSAGE_LENGTH {
            let max_length = Self::MAX_MESSAGE_LENGTH - truncated_marker.len();
            let mut truncated = utils::substr(message, 0, Some(max_length)).to_vec();
            if html {
                truncated = trim_partial_html_tag(&truncated);
                let mut closing = closing_html_tags_for(&update_open_html_tags(&truncated, &[]));
                while !truncated.is_empty() && truncated.len() + closing.len() > max_length {
                    truncated = trim_partial_html_tag(utils::substr(
                        &truncated,
                        0,
                        Some(truncated.len().saturating_sub(1)),
                    ));
                    closing = closing_html_tags_for(&update_open_html_tags(&truncated, &[]));
                }
                truncated.extend_from_slice(&closing);
            }
            truncated.extend_from_slice(truncated_marker);
            return vec![truncated];
        }
        if html && message.len() > Self::MAX_MESSAGE_LENGTH {
            return split_html_message(message, Self::MAX_MESSAGE_LENGTH);
        }
        let mut chunks = Vec::new();
        let mut rest = message;
        while !rest.is_empty() {
            // cut at a character boundary so no chunk ends in the middle of a multibyte character
            let mut chunk = utils::substr(rest, 0, Some(Self::MAX_MESSAGE_LENGTH));
            if chunk.is_empty() {
                chunk = &rest[..rest.len().min(Self::MAX_MESSAGE_LENGTH)];
            }
            chunks.push(chunk.to_vec());
            rest = &rest[chunk.len()..];
        }
        chunks
    }

    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    const fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }
}

/// `setParseMode()`'s check.
fn validate_parse_mode(parse_mode: Option<&str>) -> Result<(), Thrown> {
    match parse_mode {
        Some(mode) if !AVAILABLE_PARSE_MODES.contains(&mode) => Err(Thrown::new(
            "InvalidArgumentException",
            format!(
                "Unknown parseMode, use one of these: {}.",
                AVAILABLE_PARSE_MODES.join(", ")
            ),
            0,
        )),
        _ => Ok(()),
    }
}

/// A string or null.
fn optional(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Into::into)
}

/// `splitHtmlMessage($message, $maxLength)`: parts that each reopen
/// the tags the part before left open, and close them.
fn split_html_message(message: &[u8], max_length: usize) -> Vec<Vec<u8>> {
    let mut chunks = Vec::new();
    let mut open_tags: Vec<OpenTag> = Vec::new();
    let mut remaining = message.to_vec();
    while !remaining.is_empty() {
        let prefix = opening_html_tags_for(&open_tags);
        let mut slice = utils::substr(
            &remaining,
            0,
            Some(max_length.saturating_sub(prefix.len()).max(1)),
        )
        .to_vec();
        let is_last = slice.len() >= remaining.len();
        if !is_last {
            slice = trim_partial_html_tag(&slice);
        }
        let mut slice_open_tags = update_open_html_tags(&slice, &open_tags);
        let mut suffix = if is_last {
            Vec::new()
        } else {
            closing_html_tags_for(&slice_open_tags)
        };
        while !is_last
            && !slice.is_empty()
            && prefix.len() + slice.len() + suffix.len() > max_length
        {
            slice = trim_partial_html_tag(utils::substr(
                &slice,
                0,
                Some(slice.len().saturating_sub(1)),
            ));
            slice_open_tags = update_open_html_tags(&slice, &open_tags);
            suffix = closing_html_tags_for(&slice_open_tags);
        }
        let mut chunk = prefix;
        chunk.extend_from_slice(&slice);
        chunk.extend_from_slice(&suffix);
        chunks.push(chunk);
        remaining = utils::substr(&remaining, slice.len(), None).to_vec();
        open_tags = if is_last { Vec::new() } else { slice_open_tags };
    }
    chunks
}

/// `trimPartialHtmlTag($html)`: without a `<` that has no `>` after it.
fn trim_partial_html_tag(html: &[u8]) -> Vec<u8> {
    let last_open = html.iter().rposition(|&b| b == b'<');
    let last_close = html.iter().rposition(|&b| b == b'>');
    match (last_open, last_close) {
        (Some(lt), None) => utils::substr(html, 0, Some(lt)).to_vec(),
        (Some(lt), Some(gt)) if lt > gt => utils::substr(html, 0, Some(lt)).to_vec(),
        _ => html.to_vec(),
    }
}

/// `updateOpenHtmlTags($html, $openTags)`: the tags still open after
/// `html`.
fn update_open_html_tags(html: &[u8], open_tags: &[OpenTag]) -> Vec<OpenTag> {
    let mut open_tags = open_tags.to_vec();
    let Ok(pattern) = Pcre::new(br"/<(\/?)([a-zA-Z][a-zA-Z0-9]*)\b[^>]*>/") else {
        return open_tags;
    };
    let mut offset = 0;
    while let Ok(Some(groups)) = pattern.captures_from(html, offset) {
        let Some(Some((start, end))) = groups.first().copied() else {
            break;
        };
        let group = |index: usize| {
            groups
                .get(index)
                .copied()
                .flatten()
                .map_or(&b""[..], |(from, to)| &html[from..to])
        };
        let name = group(2).to_ascii_lowercase();
        if group(1) == b"/" {
            if let Some(index) = open_tags.iter().rposition(|tag| tag.name == name) {
                open_tags.remove(index);
            }
        } else {
            open_tags.push(OpenTag {
                name,
                raw: html[start..end].to_vec(),
            });
        }
        offset = end.max(start + 1);
    }
    open_tags
}

/// `closingHtmlTagsFor($openTags)`.
fn closing_html_tags_for(open_tags: &[OpenTag]) -> Vec<u8> {
    let mut closing = Vec::new();
    for tag in open_tags.iter().rev() {
        closing.extend_from_slice(b"</");
        closing.extend_from_slice(&tag.name);
        closing.push(b'>');
    }
    closing
}

/// `openingHtmlTagsFor($openTags)`.
fn opening_html_tags_for(open_tags: &[OpenTag]) -> Vec<u8> {
    open_tags.iter().flat_map(|tag| tag.raw.clone()).collect()
}

impl AbstractProcessingHandler for TelegramBotHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    /// `handleBatch($records)`: the records this handler takes, processed,
    /// as one message.
    fn handle_batch(&self, records: Vec<LogRecord>) -> Result<(), Thrown> {
        let mut messages = Vec::new();
        for record in records {
            if !self.base.is_handling(&record) {
                continue;
            }
            let record = if self.base.has_processors() {
                self.base.process_record(record)?
            } else {
                record
            };
            messages.push(record);
        }
        if !messages.is_empty() {
            let formatted = self.get_formatter()?.format_batch(&messages)?;
            self.send(ops::to_string(&formatted)?.as_bytes())?;
        }
        Ok(())
    }

    /// `write($record)`: `send($record->formatted)`.
    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        self.send(ops::to_string(&record.formatted)?.as_bytes())
    }
}

processing_handler!(TelegramBotHandler, reset = reset_handler);
