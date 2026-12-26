//! SlackRecordTest.php at monolog/monolog e371dd28.
//!
//! PHP's constructor takes eight arguments; [`slack_record`] builds the
//! record the same way with the setters.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/Slack/SlackRecordTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_seldaek_monolog::formatter::FormatterInterface;
use php2rs_seldaek_monolog::handler::slack::SlackRecord;
use php2rs_seldaek_monolog::throwable::ThrowableObject;
use php2rs_seldaek_monolog::{Level, LogRecord, SharedFormatter};
use rstest::rstest;

use crate::support::{Record, array, record};

/// `new SlackRecord($channel, $username, $useAttachment, $userIcon,
/// $useShortAttachment, $includeContextAndExtra, $excludeFields,
/// $formatter)`.
#[expect(
    clippy::fn_params_excessive_bools,
    clippy::too_many_arguments,
    reason = "PHP's constructor arguments"
)]
fn slack_record(
    channel: Option<&str>,
    username: Option<&str>,
    use_attachment: bool,
    user_icon: Option<&str>,
    use_short_attachment: bool,
    include_context_and_extra: bool,
    exclude_fields: &[&str],
    formatter: Option<SharedFormatter>,
) -> SlackRecord {
    let mut slack_record = SlackRecord::default();
    slack_record
        .set_channel(channel)
        .set_username(username)
        .use_attachment(use_attachment)
        .set_user_icon(user_icon)
        .use_short_attachment(use_short_attachment)
        .include_context_and_extra(include_context_and_extra)
        .exclude_fields(exclude_fields)
        .set_formatter(formatter);
    slack_record
}

/// `getRecord($level, $message, $context)`.
fn get_record(level: Level, message: &'static str, context: PhpArray) -> LogRecord {
    Record {
        level,
        message,
        context,
        ..Record::default()
    }
    .build()
}

/// `$data[$a][$b]...`, null when a key is not set.
fn at(data: &PhpArray, path: &[Key]) -> Value {
    let mut value = Value::Array(data.clone());
    for key in path {
        value = match value {
            Value::Array(array) => array.get(key).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        };
    }
    value
}

fn s(key: &str) -> Key {
    Key::from(key)
}

/// The first attachment's `fields`.
fn fields(data: &PhpArray) -> Value {
    at(data, &[s("attachments"), Key::Int(0), s("fields")])
}

/// A `['title' => ..., 'value' => ..., 'short' => false]` field.
fn field(title: &str, value: Value) -> Value {
    Value::Array(array([
        ("title", title.into()),
        ("value", value),
        ("short", false.into()),
    ]))
}

fn list(values: Vec<Value>) -> Value {
    let mut array = PhpArray::new();
    for (index, value) in (0_i64..).zip(values) {
        array.insert(index, value);
    }
    Value::Array(array)
}

/// A formatter mock: the message and a suffix.
struct SuffixFormatter(&'static str);

impl FormatterInterface for SuffixFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        Ok(format!("{}{}", record.message, self.0).as_str().into())
    }

    fn format_batch(&self, _records: &[LogRecord]) -> Result<Value, Thrown> {
        Ok(Value::Null)
    }
}

#[rstest]
#[case::debug(Level::Debug, SlackRecord::COLOR_DEFAULT)]
#[case::info(Level::Info, SlackRecord::COLOR_GOOD)]
#[case::notice(Level::Notice, SlackRecord::COLOR_GOOD)]
#[case::warning(Level::Warning, SlackRecord::COLOR_WARNING)]
#[case::error(Level::Error, SlackRecord::COLOR_DANGER)]
#[case::critical(Level::Critical, SlackRecord::COLOR_DANGER)]
#[case::alert(Level::Alert, SlackRecord::COLOR_DANGER)]
#[case::emergency(Level::Emergency, SlackRecord::COLOR_DANGER)]
fn testGetAttachmentColor(#[case] log_level: Level, #[case] expected_colour: &str) {
    assert_eq!(
        expected_colour,
        SlackRecord::get_attachment_color(log_level)
    );
}

#[test]
fn testAddsChannel() {
    let slack_record = slack_record(Some("#test"), None, true, None, false, false, &[], None);
    let data = slack_record.get_slack_data(&record()).unwrap();
    assert_eq!(Value::from("#test"), at(&data, &[s("channel")]));
}

#[test]
fn testNoUsernameByDefault() {
    let data = SlackRecord::default().get_slack_data(&record()).unwrap();
    assert!(!data.contains_key(&s("username")));
}

#[rstest]
#[case::empty(PhpArray::new(), "[]")]
#[case::multiple_dimensions(
    { let mut a = PhpArray::new(); a.insert(0, list(vec![1.into(), 2.into()])); a },
    "[\n    [\n        1,\n        2\n    ]\n]"
)]
#[case::numeric_keys(array([("library", "monolog".into())]), "{\n    \"library\": \"monolog\"\n}")]
#[case::single_dimension(
    { let Value::Array(a) = list(vec![1.into(), "Hello".into(), "Jordi".into()]) else { unreachable!() }; a },
    "[1,\"Hello\",\"Jordi\"]"
)]
fn testStringify(#[case] fields: PhpArray, #[case] expected_result: &str) {
    let slack_record = slack_record(
        Some("#test"),
        Some("test"),
        true,
        None,
        true,
        true,
        &[],
        None,
    );
    assert_eq!(expected_result, slack_record.stringify(&fields).unwrap());
}

#[test]
fn testAddsCustomUsername() {
    let slack_record = slack_record(
        None,
        Some("Monolog bot"),
        true,
        None,
        false,
        false,
        &[],
        None,
    );
    let data = slack_record.get_slack_data(&record()).unwrap();
    assert_eq!(Value::from("Monolog bot"), at(&data, &[s("username")]));
}

#[test]
fn testNoIcon() {
    let data = SlackRecord::default().get_slack_data(&record()).unwrap();
    assert!(!data.contains_key(&s("icon_emoji")));
}

#[test]
fn testAddsIcon() {
    let record = record();
    let data = slack_record(None, None, false, Some("ghost"), false, false, &[], None)
        .get_slack_data(&record)
        .unwrap();
    let data2 = slack_record(
        None,
        None,
        false,
        Some("http://github.com/Seldaek/monolog"),
        false,
        false,
        &[],
        None,
    )
    .get_slack_data(&record)
    .unwrap();
    assert_eq!(
        (
            Value::from(":ghost:"),
            Value::from("http://github.com/Seldaek/monolog")
        ),
        (at(&data, &[s("icon_emoji")]), at(&data2, &[s("icon_url")]))
    );
}

#[test]
fn testAttachmentsNotPresentIfNoAttachment() {
    let data = slack_record(None, None, false, None, false, false, &[], None)
        .get_slack_data(&record())
        .unwrap();
    assert!(!data.contains_key(&s("attachments")));
}

#[test]
fn testAddsOneAttachment() {
    let data = SlackRecord::default().get_slack_data(&record()).unwrap();
    assert!(matches!(
        at(&data, &[s("attachments"), Key::Int(0)]),
        Value::Array(_)
    ));
}

#[test]
fn testTextEqualsMessageIfNoAttachment() {
    let data = slack_record(None, None, false, None, false, false, &[], None)
        .get_slack_data(&get_record(Level::Warning, "Test message", PhpArray::new()))
        .unwrap();
    assert_eq!(Value::from("Test message"), at(&data, &[s("text")]));
}

#[test]
fn testTextEqualsFormatterOutput() {
    let mut slack_record = slack_record(
        None,
        None,
        false,
        None,
        false,
        false,
        &[],
        Some(Arc::new(SuffixFormatter("test"))),
    );
    let message = "Test message";
    let data = slack_record
        .get_slack_data(&get_record(Level::Warning, message, PhpArray::new()))
        .unwrap();
    slack_record.set_formatter(Some(Arc::new(SuffixFormatter("test1"))));
    let data2 = slack_record
        .get_slack_data(&get_record(Level::Warning, message, PhpArray::new()))
        .unwrap();
    assert_eq!(
        (
            Value::from("Test messagetest"),
            Value::from("Test messagetest1")
        ),
        (at(&data, &[s("text")]), at(&data2, &[s("text")]))
    );
}

#[test]
fn testAddsFallbackAndTextToAttachment() {
    let data = SlackRecord::default()
        .get_slack_data(&get_record(Level::Warning, "Test message", PhpArray::new()))
        .unwrap();
    assert_eq!(
        (Value::from("Test message"), Value::from("Test message")),
        (
            at(&data, &[s("attachments"), Key::Int(0), s("text")]),
            at(&data, &[s("attachments"), Key::Int(0), s("fallback")])
        )
    );
}

#[rstest]
#[case::error(Level::Error, SlackRecord::COLOR_DANGER)]
#[case::emergency(Level::Emergency, SlackRecord::COLOR_DANGER)]
#[case::warning(Level::Warning, SlackRecord::COLOR_WARNING)]
#[case::info(Level::Info, SlackRecord::COLOR_GOOD)]
#[case::debug(Level::Debug, SlackRecord::COLOR_DEFAULT)]
fn testMapsLevelToColorAttachmentColor(#[case] level: Level, #[case] color: &str) {
    let data = SlackRecord::default()
        .get_slack_data(&get_record(level, "test", PhpArray::new()))
        .unwrap();
    assert_eq!(
        Value::from(color),
        at(&data, &[s("attachments"), Key::Int(0), s("color")])
    );
}

#[test]
fn testAddsShortAttachmentWithoutContextAndExtra() {
    let data = slack_record(None, None, true, None, true, false, &[], None)
        .get_slack_data(&get_record(
            Level::Error,
            "test",
            array([("test", 1.into())]),
        ))
        .unwrap();
    assert_eq!(
        (Value::from("ERROR"), Value::Array(PhpArray::new())),
        (
            at(&data, &[s("attachments"), Key::Int(0), s("title")]),
            fields(&data)
        )
    );
}

/// A record with context `['test' => 1]` and extra `['tags' => ['web']]`.
fn record_with_context_and_extra() -> LogRecord {
    Record {
        level: Level::Error,
        message: "test",
        context: array([("test", 1.into())]),
        extra: array([("tags", list(vec!["web".into()]))]),
        ..Record::default()
    }
    .build()
}

#[test]
fn testAddsShortAttachmentWithContextAndExtra() {
    let data = slack_record(None, None, true, None, true, true, &[], None)
        .get_slack_data(&record_with_context_and_extra())
        .unwrap();
    assert_eq!(
        (
            Value::from("ERROR"),
            list(vec![
                field(
                    "Extra",
                    "```{\n    \"tags\": [\n        \"web\"\n    ]\n}```".into()
                ),
                field("Context", "```{\n    \"test\": 1\n}```".into()),
            ])
        ),
        (
            at(&data, &[s("attachments"), Key::Int(0), s("title")]),
            fields(&data)
        )
    );
}

#[test]
fn testAddsLongAttachmentWithoutContextAndExtra() {
    let data = slack_record(None, None, true, None, false, false, &[], None)
        .get_slack_data(&get_record(
            Level::Error,
            "test",
            array([("test", 1.into())]),
        ))
        .unwrap();
    assert_eq!(
        (
            Value::from("Message"),
            list(vec![field("Level", "ERROR".into())])
        ),
        (
            at(&data, &[s("attachments"), Key::Int(0), s("title")]),
            fields(&data)
        )
    );
}

#[test]
fn testAddsLongAttachmentWithContextAndExtra() {
    let data = slack_record(None, None, true, None, false, true, &[], None)
        .get_slack_data(&record_with_context_and_extra())
        .unwrap();
    assert_eq!(
        (
            Value::from("Message"),
            list(vec![
                field("Level", "ERROR".into()),
                field("Tags", "```[\"web\"]```".into()),
                field("Test", 1.into()),
            ])
        ),
        (
            at(&data, &[s("attachments"), Key::Int(0), s("title")]),
            fields(&data)
        )
    );
}

#[test]
fn testAddsTimestampToAttachment() {
    let record = record();
    let data = SlackRecord::default().get_slack_data(&record).unwrap();
    assert_eq!(
        Value::from(record.datetime.date().get_timestamp()),
        at(&data, &[s("attachments"), Key::Int(0), s("ts")])
    );
}

#[test]
fn testContextHasException() {
    let record = get_record(
        Level::Critical,
        "This is a critical message.",
        array([(
            "exception",
            ThrowableObject::new(Thrown::new("Exception", "", 0)).object(),
        )]),
    );
    let data = slack_record(None, None, true, None, false, true, &[], None)
        .get_slack_data(&record)
        .unwrap();
    assert!(matches!(
        at(
            &data,
            &[
                s("attachments"),
                Key::Int(0),
                s("fields"),
                Key::Int(1),
                s("value")
            ]
        ),
        Value::String(_)
    ));
}

#[test]
fn testExcludeExtraAndContextFields() {
    let record = Record {
        level: Level::Warning,
        message: "test",
        context: array([(
            "info",
            Value::Array(array([
                ("library", "monolog".into()),
                ("author", "Jordi".into()),
            ])),
        )]),
        extra: array([("tags", list(vec!["web".into(), "cli".into()]))]),
        ..Record::default()
    }
    .build();
    let data = slack_record(
        None,
        None,
        true,
        None,
        false,
        true,
        &["context.info.library", "extra.tags.1"],
        None,
    )
    .get_slack_data(&record)
    .unwrap();
    // PHP checks only the first expected field (the loop breaks).
    let expected = field("Info", "```{\n    \"author\": \"Jordi\"\n}```".into());
    let Value::Array(fields) = fields(&data) else {
        panic!("no fields");
    };
    assert!(fields.values().any(|field| *field == expected));
}

#[test]
fn testExcludeFieldsIgnoresPathsThroughNonArrayValues() {
    let record = Record {
        context: array([("info", "monolog".into())]),
        ..Record::default()
    }
    .build();
    let data = slack_record(
        None,
        None,
        true,
        None,
        false,
        true,
        &["datetime.foo", "message.0", "context.info.0"],
        None,
    )
    .get_slack_data(&record)
    .unwrap();
    assert_eq!(
        Value::from("test"),
        at(&data, &[s("attachments"), Key::Int(0), s("fallback")])
    );
    let expected = field("Info", "monolog".into());
    let Value::Array(fields) = fields(&data) else {
        panic!("no fields");
    };
    assert!(fields.values().any(|field| *field == expected));
}
