//! LineFormatterTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's. Exceptions are php2rs-compatibility-tools `Thrown`s placed
//! at this file and line ([`ThrowableObject::at`]). Tests on PHP's own
//! stack traces (`TestSuite.php` frames) use a trace set here. A
//! `SoapFault` is an exception with `faultcode`, `faultactor` and `detail`
//! properties.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/LineFormatterTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{GenericObject, StringableObject};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, stream};
use php2rs_seldaek_monolog::formatter::{FormatterInterface, LineFormatter};
use php2rs_seldaek_monolog::throwable::{Frame, ThrowableObject};
use php2rs_seldaek_monolog::{Level, LogRecord};
use rstest::rstest;

use crate::support::{Record, array, soap_detail_object, soap_fault, today};

fn format(formatter: &LineFormatter, record: &LogRecord) -> String {
    formatter.format_line(record).unwrap()
}

fn exception(class: &str, message: &str, line: u32) -> ThrowableObject {
    ThrowableObject::new(Thrown::new(class, message, 0)).at(file!(), i64::from(line))
}

/// A trace like PHPUnit's, for the stack trace tests.
fn with_trace(e: ThrowableObject) -> ThrowableObject {
    e.with_trace(vec![
        Frame {
            file: Some("/app/vendor/phpunit/phpunit/src/Framework/TestCase.php".into()),
            line: Some(1),
            function: "runTest".into(),
            class: Some("PHPUnit\\Framework\\TestCase".into()),
            call_type: Some("->".into()),
        },
        Frame {
            file: Some("/app/vendor/phpunit/phpunit/src/Framework/TestSuite.php".into()),
            line: Some(2),
            function: "run".into(),
            class: Some("PHPUnit\\Framework\\TestSuite".into()),
            call_type: Some("->".into()),
        },
        Frame {
            file: Some("/app/vendor/phpunit/phpunit/src/TextUI/TestRunner.php".into()),
            line: Some(3),
            function: "run".into(),
            class: Some("PHPUnit\\TextUI\\TestRunner".into()),
            call_type: Some("->".into()),
        },
    ])
}

fn date_formatter() -> LineFormatter {
    LineFormatter::new(None, Some("Y-m-d"))
}

#[test]
fn testDefFormatWithString() {
    let message = format(
        &date_formatter(),
        &Record {
            message: "foo",
            channel: "log",
            ..Record::default()
        }
        .build(),
    );
    assert_eq!(format!("[{}] log.WARNING: foo [] []\n", today()), message);
}

#[test]
fn testDefFormatWithArrayContext() {
    let message = format(
        &date_formatter(),
        &Record {
            level: Level::Error,
            message: "foo",
            channel: "meh",
            context: array([
                ("foo", "bar".into()),
                ("baz", "qux".into()),
                ("bool", false.into()),
                ("null", Value::Null),
            ]),
            ..Record::default()
        }
        .build(),
    );
    assert_eq!(
        format!(
            "[{}] meh.ERROR: foo {{\"foo\":\"bar\",\"baz\":\"qux\",\"bool\":false,\"null\":null}} []\n",
            today()
        ),
        message
    );
}

#[test]
fn testDefFormatExtras() {
    let message = format(
        &date_formatter(),
        &Record {
            level: Level::Error,
            message: "log",
            channel: "meh",
            extra: array([("ip", "127.0.0.1".into())]),
            ..Record::default()
        }
        .build(),
    );
    assert_eq!(
        format!("[{}] meh.ERROR: log [] {{\"ip\":\"127.0.0.1\"}}\n", today()),
        message
    );
}

#[test]
fn testFormatExtras() {
    let formatter = LineFormatter::new(
        Some("[%datetime%] %channel%.%level_name%: %message% %context% %extra.file% %extra%\n"),
        Some("Y-m-d"),
    );
    let message = format(
        &formatter,
        &Record {
            level: Level::Error,
            message: "log",
            channel: "meh",
            extra: array([("ip", "127.0.0.1".into()), ("file", "test".into())]),
            ..Record::default()
        }
        .build(),
    );
    assert_eq!(
        format!(
            "[{}] meh.ERROR: log [] test {{\"ip\":\"127.0.0.1\"}}\n",
            today()
        ),
        message
    );
}

#[test]
fn testContextAndExtraOptionallyNotShownIfEmpty() {
    let mut formatter = date_formatter();
    formatter.ignore_empty_context_and_extra(true);
    let message = format(
        &formatter,
        &Record {
            level: Level::Error,
            message: "log",
            channel: "meh",
            ..Record::default()
        }
        .build(),
    );
    assert_eq!(format!("[{}] meh.ERROR: log  \n", today()), message);
}

#[test]
fn testContextAndExtraReplacement() {
    let formatter = LineFormatter::new(Some("%context.foo% => %extra.foo%"), None);
    let message = format(
        &formatter,
        &Record {
            level: Level::Error,
            message: "log",
            channel: "meh",
            context: array([("foo", "bar".into())]),
            extra: array([("foo", "xbar".into())]),
            ..Record::default()
        }
        .build(),
    );
    assert_eq!("bar => xbar", message);
}

#[test]
fn testDefFormatWithObject() {
    let foo = Value::new_object(GenericObject::new(
        "Monolog\\Formatter\\TestFoo",
        array([("foo", "fooValue".into())]),
    ));
    let bar = StringableObject::object("Monolog\\Formatter\\TestBar", "bar");
    let resource = stream::fopen(b"php://memory", b"rb").unwrap().unwrap();
    let message = format(
        &date_formatter(),
        &Record {
            level: Level::Error,
            message: "foobar",
            channel: "meh",
            extra: array([
                ("foo", foo),
                ("bar", bar),
                ("baz", Value::Array(PhpArray::new())),
                ("res", Value::Resource(resource)),
            ]),
            ..Record::default()
        }
        .build(),
    );
    assert_eq!(
        format!(
            "[{}] meh.ERROR: foobar [] {{\"foo\":{{\"Monolog\\\\Formatter\\\\TestFoo\":{{\"foo\":\"fooValue\"}}}},\"bar\":{{\"Monolog\\\\Formatter\\\\TestBar\":\"bar\"}},\"baz\":[],\"res\":\"[resource(stream)]\"}}\n",
            today()
        ),
        message
    );
}

#[test]
fn testDefFormatWithException() {
    let line = line!() + 1;
    let e = exception("RuntimeException", "Foo", line);
    let message = format(
        &date_formatter(),
        &Record {
            level: Level::Critical,
            message: "foobar",
            channel: "core",
            context: array([("exception", e.object())]),
            ..Record::default()
        }
        .build(),
    );
    assert_eq!(
        format!(
            "[{}] core.CRITICAL: foobar {{\"exception\":\"[object] (RuntimeException(code: 0): Foo at {}:{line})\"}} []\n",
            today(),
            file!()
        ),
        message
    );
}

#[test]
fn testDefFormatWithExceptionAndStacktrace() {
    let mut formatter = date_formatter();
    formatter.include_stacktraces(true, None);
    let line = line!() + 1;
    let e = with_trace(exception("RuntimeException", "Foo", line));
    let message = format(
        &formatter,
        &Record {
            level: Level::Critical,
            message: "foobar",
            channel: "core",
            context: array([("exception", e.object())]),
            ..Record::default()
        }
        .build(),
    );
    assert!(message.starts_with(&format!(
        "[{}] core.CRITICAL: foobar {{\"exception\":\"[object] (RuntimeException(code: 0): Foo at {}:{line})\n[stacktrace]\n#0",
        today(),
        file!()
    )));
}

#[test]
fn testInlineLineBreaksRespectsEscapedBackslashes() {
    let mut formatter = date_formatter();
    formatter.allow_inline_line_breaks(true);
    let one = Value::Array(array([("test", "foo\nbar\\name-with-n".into())]));
    let two = Value::Array(PhpArray::list([
        "indexed\narrays\nwithout\nkey".into(),
        "foo\nbar\\name-with-n".into(),
    ]));
    let three = Value::Array(PhpArray::list([
        Value::Array(array([("first", "multi-dimensional\narrays".into())])),
        Value::Array(array([("second", "foo\nbar\\name-with-n".into())])),
    ]));
    assert_eq!(
        [
            "{\"test\":\"foo\nbar\\\\name-with-n\"}",
            "[\"indexed\narrays\nwithout\nkey\",\"foo\nbar\\\\name-with-n\"]",
            "[{\"first\":\"multi-dimensional\narrays\"},{\"second\":\"foo\nbar\\\\name-with-n\"}]",
        ],
        [
            formatter.stringify(&one).unwrap(),
            formatter.stringify(&two).unwrap(),
            formatter.stringify(&three).unwrap(),
        ]
    );
}

fn trace_of(formatter: &LineFormatter) -> String {
    let e = with_trace(exception("RuntimeException", "Foo", line!()));
    let message = format(
        formatter,
        &Record {
            level: Level::Critical,
            context: array([("exception", e.object())]),
            ..Record::default()
        }
        .build(),
    );
    message
        .split_once("[stacktrace]")
        .map_or_else(String::new, |(_, trace)| trace.to_owned())
}

#[test]
fn testDefFormatWithExceptionAndStacktraceParserFull() {
    let mut formatter = date_formatter();
    formatter.include_stacktraces(true, Some(Arc::new(|line: &str| Some(line.to_owned()))));
    let trace = trace_of(&formatter);
    assert!(trace.contains("TestSuite.php") && trace.contains("TestRunner.php"));
}

#[test]
fn testDefFormatWithExceptionAndStacktraceParserCustom() {
    let mut formatter = date_formatter();
    formatter.include_stacktraces(
        true,
        Some(Arc::new(|line: &str| {
            (!line.contains("TestSuite.php")).then(|| line.to_owned())
        })),
    );
    let trace = trace_of(&formatter);
    assert!(!trace.contains("TestSuite.php") && trace.contains("TestRunner.php"));
}

#[test]
fn testDefFormatWithExceptionAndStacktraceParserEmpty() {
    let mut formatter = date_formatter();
    formatter.include_stacktraces(true, Some(Arc::new(|_: &str| None)));
    let e = with_trace(exception("RuntimeException", "Foo", line!()));
    let message = format(
        &formatter,
        &Record {
            level: Level::Critical,
            context: array([("exception", e.object())]),
            ..Record::default()
        }
        .build(),
    );
    assert!(!message.contains("[stacktrace]") && message.ends_with("\"} []\n"));
}

#[test]
fn testDefFormatWithPreviousException() {
    let previous_line = line!() + 1;
    let previous = exception("LogicException", "Wut?", previous_line);
    let line = line!() + 1;
    let e = exception("RuntimeException", "Foo", line).with_previous(previous);
    let message = format(
        &date_formatter(),
        &Record {
            level: Level::Critical,
            message: "foobar",
            channel: "core",
            context: array([("exception", e.object())]),
            ..Record::default()
        }
        .build(),
    );
    assert_eq!(
        format!(
            "[{}] core.CRITICAL: foobar {{\"exception\":\"[object] (RuntimeException(code: 0): Foo at {file}:{line})\\n[previous exception] [object] (LogicException(code: 0): Wut? at {file}:{previous_line})\"}} []\n",
            today(),
            file = file!()
        ),
        message
    );
}

#[test]
fn testBatchFormat() {
    let message = date_formatter()
        .format_batch(&[
            Record {
                level: Level::Critical,
                message: "bar",
                channel: "test",
                ..Record::default()
            }
            .build(),
            Record {
                level: Level::Warning,
                message: "foo",
                channel: "log",
                ..Record::default()
            }
            .build(),
        ])
        .unwrap();
    assert_eq!(
        Value::from(format!(
            "[{0}] test.CRITICAL: bar [] []\n[{0}] log.WARNING: foo [] []\n",
            today()
        )),
        message
    );
}

#[test]
fn testFormatShouldStripInlineLineBreaks() {
    let message = format(
        &date_formatter(),
        &Record {
            message: "foo\nbar",
            ..Record::default()
        }
        .build(),
    );
    assert!(message.contains("foo bar"));
}

#[test]
fn testFormatShouldNotStripInlineLineBreaksWhenFlagIsSet() {
    let mut formatter = date_formatter();
    formatter.allow_inline_line_breaks(true);
    let message = format(
        &formatter,
        &Record {
            message: "foo\nbar",
            ..Record::default()
        }
        .build(),
    );
    assert!(message.contains("foo\nbar"));
}

#[test]
fn testIndentStackTraces() {
    let mut formatter = LineFormatter::default();
    formatter.include_stacktraces(true, None);
    formatter.indent_stacktraces("    ");
    let e = with_trace(exception("RuntimeException", "lala", line!()));
    let message = format(
        &formatter,
        &Record {
            message: "foo",
            context: array([("exception", e.object())]),
            ..Record::default()
        }
        .build(),
    );
    assert!(
        message.contains("    [stacktrace]")
            && message.contains("    #0")
            && message.contains("    #1")
    );
}

#[test]
fn testBasePath() {
    let mut formatter = LineFormatter::default();
    formatter.include_stacktraces(true, None);
    formatter.set_base_path("/app");
    formatter.indent_stacktraces("    ");
    let e = with_trace(exception("RuntimeException", "lala", line!()));
    let message = format(
        &formatter,
        &Record {
            message: "foo",
            context: array([("exception", e.object())]),
            ..Record::default()
        }
        .build(),
    );
    assert!(
        message.contains("    [stacktrace]")
            && message.contains("    #0 vendor/phpunit/phpunit/src/Framework/TestCase.php")
            && message.contains("    #1 vendor/phpunit/phpunit/")
    );
}

#[rstest]
#[case::info_no_max_length(None, Level::Info, "INFO")]
#[case::error_max_length_3(Some(3), Level::Error, "ERR")]
#[case::debug_max_length_2(Some(2), Level::Debug, "DE")]
fn testMaxLevelNameLength(
    #[case] max_length: Option<usize>,
    #[case] log_level: Level,
    #[case] expected_level_name: &str,
) {
    let mut formatter = LineFormatter::default();
    formatter.set_max_level_name_length(max_length);
    let message = format(
        &formatter,
        &Record {
            level: log_level,
            message: "foo\nbar",
            ..Record::default()
        }
        .build(),
    );
    assert!(message.contains(&format!("test.{expected_level_name}:")));
}

/// The trait method, through the shared interface.
#[test]
fn format_through_the_interface_is_a_string() {
    let formatted = LineFormatter::default()
        .format(&Record::default().build())
        .unwrap();
    assert!(matches!(formatted, Value::String(_)));
}

/// The line for a `SoapFault` thrown at `line` with `detail`.
fn soap_fault_line(detail: Value, line: u32) -> String {
    format(
        &date_formatter(),
        &Record {
            level: Level::Critical,
            message: "foobar",
            channel: "core",
            context: array([("exception", soap_fault(file!(), line, detail).object())]),
            ..Record::default()
        }
        .build(),
    )
}

#[test]
fn testDefFormatWithSoapFaultException() {
    let line = line!();
    let first = soap_fault_line("world".into(), line);
    let second = soap_fault_line(soap_detail_object(), line);
    assert_eq!(
        (first, second),
        (
            format!(
                "[{}] core.CRITICAL: foobar {{\"exception\":\"[object] (SoapFault(code: 0 faultcode: foo faultactor: hello detail: world): bar at {}:{line})\"}} []\n",
                today(),
                file!()
            ),
            format!(
                "[{}] core.CRITICAL: foobar {{\"exception\":\"[object] (SoapFault(code: 0 faultcode: foo faultactor: hello detail: {{\\\"bar\\\":{{\\\"biz\\\":\\\"baz\\\"}},\\\"foo\\\":\\\"world\\\"}}): bar at {}:{line})\"}} []\n",
                today(),
                file!()
            ),
        )
    );
}

#[test]
fn testLevelPlaceholderUsesInternalValueByDefault() {
    let formatter = LineFormatter::new(Some("%level%"), None);
    assert_eq!("300", format(&formatter, &Record::default().build()));
}

#[test]
fn testLevelPlaceholderUsesRfc5424LevelWhenOptedIn() {
    let mut formatter = LineFormatter::new(Some("%level%"), None);
    formatter.normalizer_mut().use_rfc5424_level(true);
    assert_eq!("4", format(&formatter, &Record::default().build()));

    formatter.normalizer_mut().use_rfc5424_level(false);
    assert_eq!("300", format(&formatter, &Record::default().build()));
}

#[test]
fn testPlaceholdersInMessageAreNotReplaced() {
    let formatter = LineFormatter::new(Some("%message% %context% %extra%"), None);
    let record = Record {
        message: "where title like '%channel%' or body like '%context%' or tag like '%context.ip'",
        context: array([("ip", "1.2.3.4".into())]),
        extra: array([("url", "/login?next=%2Fadmin".into())]),
        ..Record::default()
    };
    assert_eq!(
        r#"where title like '%channel%' or body like '%context%' or tag like '%context.ip' {"ip":"1.2.3.4"} {"url":"/login?next=%2Fadmin"}"#,
        format(&formatter, &record.build())
    );
}

#[test]
fn testPlaceholdersInContextAndExtraValuesAreNotReplaced() {
    let formatter = LineFormatter::new(
        Some("%context.a% | %extra.b% | %context% | %level_name%"),
        None,
    );
    let record = Record {
        context: array([
            ("a", "%level_name% %extra.b%".into()),
            ("c", "%context.missing%".into()),
        ]),
        extra: array([("b", "%message%".into())]),
        ..Record::default()
    };
    assert_eq!(
        r#"%level_name% %extra.b% | %message% | {"c":"%context.missing%"} | WARNING"#,
        format(&formatter, &record.build())
    );
}

#[test]
fn testLeftoverPlaceholdersAreRemovedFromTheFormatOnly() {
    let formatter = LineFormatter::new(
        Some("%context.missing%[%message%]%extra.missing% 100%%context.foo%"),
        None,
    );
    let record = Record {
        message: "see %context.missing%",
        context: array([("foo", "bar".into())]),
        ..Record::default()
    };
    assert_eq!(
        "[see %context.missing%] 100%bar",
        format(&formatter, &record.build())
    );
}

#[test]
fn testFormatChangedAfterConstructionIsUsed() {
    let mut formatter = LineFormatter::new(Some("%message%"), None);
    let record = Record {
        message: "foo",
        ..Record::default()
    }
    .build();
    assert_eq!("foo", format(&formatter, &record));

    formatter.set_format("%level_name%: %message%");
    assert_eq!("WARNING: foo", format(&formatter, &record));
}
