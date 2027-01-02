//! `SlackRecord`: turns a log record into Slack's message payload, with
//! attachments, fields, colors, a username and an icon.
//!
//! PHP makes the `NormalizerFormatter` only when context and extra are
//! included, and `stringify()` fails without it; here it always exists.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/Slack/SlackRecord.php

use std::fmt;

use php2rs_compatibility_tools::value::json::JSON_PRETTY_PRINT;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};

use crate::formatter::NormalizerFormatter;
use crate::utils::{self, DEFAULT_JSON_FLAGS};
use crate::{Level, LogRecord, SharedFormatter, filter_url};

/// `SlackRecord`: turns a log record into Slack's message payload, with
/// attachments, fields, colors, a username and an icon.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "PHP's constructor takes these three switches"
)]
pub struct SlackRecord {
    channel: Option<String>,
    username: Option<String>,
    user_icon: Option<String>,
    use_attachment: bool,
    use_short_attachment: bool,
    include_context_and_extra: bool,
    exclude_fields: Vec<String>,
    formatter: Option<SharedFormatter>,
    normalizer_formatter: NormalizerFormatter,
}

impl fmt::Debug for SlackRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SlackRecord")
            .field("channel", &self.channel)
            .field("username", &self.username)
            .field("user_icon", &self.user_icon)
            .finish_non_exhaustive()
    }
}

impl Default for SlackRecord {
    /// `new SlackRecord()`: attachments, nothing else.
    fn default() -> Self {
        Self {
            channel: None,
            username: None,
            user_icon: None,
            use_attachment: true,
            use_short_attachment: false,
            include_context_and_extra: false,
            exclude_fields: Vec::new(),
            formatter: None,
            normalizer_formatter: NormalizerFormatter::default(),
        }
    }
}

impl SlackRecord {
    /// `COLOR_DANGER`.
    pub const COLOR_DANGER: &str = "danger";
    /// `COLOR_WARNING`.
    pub const COLOR_WARNING: &str = "warning";
    /// `COLOR_GOOD`.
    pub const COLOR_GOOD: &str = "good";
    /// `COLOR_DEFAULT`.
    pub const COLOR_DEFAULT: &str = "#e3e4e6";

    /// `getSlackData($record)`: the payload Slack takes.
    pub fn get_slack_data(&self, record: &LogRecord) -> Result<PhpArray, Thrown> {
        let mut data_array = PhpArray::new();
        if let Some(username) = &self.username {
            data_array.insert("username", username.as_str().into());
        }
        if let Some(channel) = &self.channel {
            data_array.insert("channel", channel.as_str().into());
        }
        let message = match &self.formatter {
            Some(formatter) if !self.use_attachment => formatter.format(record)?,
            _ => record.message.as_str().into(),
        };
        let record_data = self.remove_excluded_fields(record);
        if self.use_attachment {
            let mut fields = PhpArray::new();
            let mut attachment = PhpArray::new();
            attachment.insert("fallback", message.clone());
            attachment.insert("text", message);
            attachment.insert("color", Self::get_attachment_color(record.level).into());
            // the fields are set below, in this place
            attachment.insert("fields", Value::Array(PhpArray::new()));
            let mut mrkdwn_in = PhpArray::new();
            mrkdwn_in.insert(0, "fields".into());
            attachment.insert("mrkdwn_in", Value::Array(mrkdwn_in));
            attachment.insert("ts", record.datetime.date().get_timestamp().into());
            attachment.insert("footer", optional(self.username.as_deref()));
            attachment.insert("footer_icon", optional(self.user_icon.as_deref()));
            let level_name = get(&record_data, "level_name");
            if self.use_short_attachment {
                attachment.insert("title", level_name);
            } else {
                attachment.insert("title", "Message".into());
                fields.insert(
                    0,
                    Value::Array(self.generate_attachment_field("Level", level_name)?),
                );
            }
            if self.include_context_and_extra {
                for key in ["extra", "context"] {
                    let Value::Array(data) = get(&record_data, key) else {
                        continue;
                    };
                    if data.is_empty() {
                        continue;
                    }
                    if self.use_short_attachment {
                        let field = self.generate_attachment_field(key, Value::Array(data))?;
                        push(&mut fields, Value::Array(field));
                    } else {
                        // Add all extra fields as individual fields in attachment
                        for field in self.generate_attachment_fields(&data)? {
                            push(&mut fields, Value::Array(field));
                        }
                    }
                }
            }
            attachment.insert("fields", Value::Array(fields));
            let mut attachments = PhpArray::new();
            attachments.insert(0, Value::Array(attachment));
            data_array.insert("attachments", Value::Array(attachments));
        } else {
            data_array.insert("text", message);
        }
        if let Some(user_icon) = &self.user_icon {
            if filter_url::is_valid_url(user_icon.as_bytes()) {
                data_array.insert("icon_url", user_icon.as_str().into());
            } else {
                data_array.insert("icon_emoji", format!(":{user_icon}:").as_str().into());
            }
        }
        Ok(data_array)
    }

    /// `getAttachmentColor($level)`.
    pub const fn get_attachment_color(level: Level) -> &'static str {
        match level {
            Level::Error | Level::Critical | Level::Alert | Level::Emergency => Self::COLOR_DANGER,
            Level::Warning => Self::COLOR_WARNING,
            Level::Info | Level::Notice => Self::COLOR_GOOD,
            Level::Debug => Self::COLOR_DEFAULT,
        }
    }

    /// `stringify($fields)`: JSON of the normalized fields, pretty when
    /// they have a second dimension or only non-numeric keys.
    pub fn stringify(&self, fields: &PhpArray) -> Result<String, Thrown> {
        let normalized = self
            .normalizer_formatter
            .normalize_value(&Value::Array(fields.clone()))?;
        let (has_second_dimension, has_only_non_numeric_keys) = match &normalized {
            Value::Array(array) => (
                array.values().any(|value| matches!(value, Value::Array(_))),
                array.keys().all(|key| matches!(key, Key::Str(_))),
            ),
            _ => (false, true),
        };
        let flags = if has_second_dimension || has_only_non_numeric_keys {
            JSON_PRETTY_PRINT | DEFAULT_JSON_FLAGS
        } else {
            DEFAULT_JSON_FLAGS
        };
        utils::json_encode(&normalized, Some(flags), false)
    }

    /// `setChannel($channel)`.
    pub fn set_channel(&mut self, channel: Option<&str>) -> &mut Self {
        self.channel = channel.map(str::to_owned);
        self
    }

    /// `setUsername($username)`.
    pub fn set_username(&mut self, username: Option<&str>) -> &mut Self {
        self.username = username.map(str::to_owned);
        self
    }

    /// `useAttachment($useAttachment)`.
    pub const fn use_attachment(&mut self, use_attachment: bool) -> &mut Self {
        self.use_attachment = use_attachment;
        self
    }

    /// `setUserIcon($userIcon)`: without the colons around an emoji
    /// name.
    pub fn set_user_icon(&mut self, user_icon: Option<&str>) -> &mut Self {
        self.user_icon = user_icon.map(|icon| icon.trim_matches(':').to_owned());
        self
    }

    /// `useShortAttachment($useShortAttachment)`.
    pub const fn use_short_attachment(&mut self, use_short_attachment: bool) -> &mut Self {
        self.use_short_attachment = use_short_attachment;
        self
    }

    /// `includeContextAndExtra($includeContextAndExtra)`.
    pub const fn include_context_and_extra(&mut self, include: bool) -> &mut Self {
        self.include_context_and_extra = include;
        self
    }

    /// `excludeFields($excludeFields)`: dotted paths in the record
    /// array, such as `context.info.library`.
    pub fn exclude_fields(&mut self, exclude_fields: &[&str]) -> &mut Self {
        self.exclude_fields = exclude_fields.iter().map(|&f| f.to_owned()).collect();
        self
    }

    /// `setFormatter($formatter)`.
    pub fn set_formatter(&mut self, formatter: Option<SharedFormatter>) -> &mut Self {
        self.formatter = formatter;
        self
    }

    /// The formatter of `setFormatter()`.
    pub fn get_formatter(&self) -> Option<SharedFormatter> {
        self.formatter.clone()
    }

    /// `generateAttachmentField($title, $value)`.
    fn generate_attachment_field(&self, title: &str, value: Value) -> Result<PhpArray, Thrown> {
        let value = match value {
            Value::Array(array) => {
                let json = self.stringify(&array)?;
                let mut text = b"```".to_vec();
                text.extend_from_slice(&json.as_bytes()[..json.len().min(1990)]);
                text.extend_from_slice(b"```");
                Value::String(PhpString::from(text))
            }
            other => other,
        };
        let mut field = PhpArray::new();
        field.insert("title", ucfirst(title).as_str().into());
        field.insert("value", value);
        field.insert("short", false.into());
        Ok(field)
    }

    /// `generateAttachmentFields($data)`.
    fn generate_attachment_fields(&self, data: &PhpArray) -> Result<Vec<PhpArray>, Thrown> {
        let Value::Array(normalized) = self
            .normalizer_formatter
            .normalize_value(&Value::Array(data.clone()))?
        else {
            return Ok(Vec::new());
        };
        normalized
            .iter()
            .map(|(key, value)| {
                let title = String::from_utf8_lossy(&key.bytes()).into_owned();
                self.generate_attachment_field(&title, value.clone())
            })
            .collect()
    }

    /// `removeExcludedFields($record)`: the record array without the
    /// excluded paths.
    fn remove_excluded_fields(&self, record: &LogRecord) -> PhpArray {
        let mut record_data = record.to_array();
        for field in &self.exclude_fields {
            let keys: Vec<&str> = field.split('.').collect();
            if let Some(last_key) = keys.last() {
                remove_path(&mut record_data, &keys, last_key);
            }
        }
        record_data
    }
}

/// The walk of `removeExcludedFields()`: down the keys while they are
/// set, and the first key equal to the last one is removed.
fn remove_path(node: &mut PhpArray, keys: &[&str], last_key: &str) {
    let Some((&key, rest)) = keys.split_first() else {
        return;
    };
    let php_key = Key::from(key);
    match node.get(&php_key) {
        None | Some(Value::Null) => return,
        Some(_) => {}
    }
    if key == last_key {
        node.remove(&php_key);
        return;
    }
    if let Some(Value::Array(child)) = node.get_mut(&php_key) {
        remove_path(child, rest, last_key);
    }
}

/// `$array[$key]`, null when not set.
fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

/// `$array[] = $value`.
fn push(array: &mut PhpArray, value: Value) {
    let key = i64::try_from(array.len()).unwrap_or(i64::MAX);
    array.insert(key, value);
}

/// A string or null.
fn optional(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Into::into)
}

/// `ucfirst($string)`.
fn ucfirst(string: &str) -> String {
    let mut chars = string.chars();
    chars.next().map_or_else(String::new, |first| {
        let mut result = String::with_capacity(string.len());
        if first.is_ascii() {
            result.push(first.to_ascii_uppercase());
        } else {
            result.push(first);
        }
        result.push_str(chars.as_str());
        result
    })
}
