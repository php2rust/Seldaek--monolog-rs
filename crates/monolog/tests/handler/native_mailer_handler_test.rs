//! NativeMailerHandlerTest.php at monolog/monolog e371dd28. The test's
//! `mail()` (the subclass's method, or the namespaced function that
//! fills `$GLOBALS['mail']`) is a mail function that keeps its calls.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/NativeMailerHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value;
use php2rs_seldaek_monolog::formatter::{HtmlFormatter, LineFormatter};
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, MailFunction, NativeMailerHandler,
};
use php2rs_seldaek_monolog::{Level, SharedFormatter};
use rstest::rstest;

use crate::support::{get_record, record_with};

/// One `mail()` call: to, subject, content, headers, parameters.
type Call = (String, String, String, String, String);
type Calls = Arc<Mutex<Vec<Call>>>;

/// The test's `mail()`, and the calls it keeps.
fn mail() -> (Calls, MailFunction) {
    let calls = Calls::default();
    let kept = calls.clone();
    let mail: MailFunction = Arc::new(move |to, subject, content, headers, parameters| {
        kept.lock().unwrap().push((
            to.to_owned(),
            String::from_utf8_lossy(subject).into_owned(),
            String::from_utf8_lossy(content).into_owned(),
            headers.to_owned(),
            parameters.to_owned(),
        ));
    });
    (calls, mail)
}

/// `newNativeMailerHandler($to, $subject, $from)`.
fn new_native_mailer_handler(to: &str, subject: &str, from: &str) -> (Calls, NativeMailerHandler) {
    let (calls, mail) = mail();
    let handler =
        NativeMailerHandler::with_mail(&[to], subject, from, Level::Error, true, 70, mail).unwrap();
    (calls, handler)
}

fn mailer() -> NativeMailerHandler {
    NativeMailerHandler::with_defaults(
        &["spammer@example.org"],
        "dear victim",
        "receiver@example.org",
    )
    .unwrap()
}

#[rstest]
#[case::constructor_header_injection(
    NativeMailerHandler::with_defaults(
        &["spammer@example.org"],
        "dear victim",
        "receiver@example.org\r\nFrom: faked@attacker.org",
    )
    .map(|_| ())
)]
#[case::setter_header_injection(
    mailer()
        .add_header(&["Content-Type: text/html\r\nFrom: faked@attacker.org"])
        .map(|_| ())
)]
#[case::setter_array_header_injection(
    mailer()
        .add_header(&["Content-Type: text/html\r\nFrom: faked@attacker.org"])
        .map(|_| ())
)]
#[case::setter_content_type_injection(
    mailer()
        .set_content_type("text/html\r\nFrom: faked@attacker.org")
        .map(|_| ())
)]
#[case::setter_encoding_injection(
    mailer().set_encoding("utf-8\r\nFrom: faked@attacker.org").map(|_| ())
)]
fn testHeaderInjection(#[case] result: Result<(), value::Thrown>) {
    assert_eq!(
        Some("InvalidArgumentException".to_owned()),
        result.err().map(|thrown| thrown.class.as_str().to_owned())
    );
}

#[rstest]
fn testSend() {
    let to = "spammer@example.org";
    let subject = "dear victim";
    let from = "receiver@example.org";

    let (calls, mailer) = new_native_mailer_handler(to, subject, from);
    mailer
        .set_formatter(Arc::new(LineFormatter::default()))
        .unwrap();
    mailer.handle_batch(Vec::new()).unwrap();

    // batch is empty, nothing sent
    let empty = calls.lock().unwrap().is_empty();

    // non-empty batch
    mailer
        .handle(record_with(Level::Error, "Foo\nBar\r\n\r\nBaz"))
        .unwrap();
    let calls = calls.lock().unwrap();
    let params = &calls[0];
    assert_eq!(
        (
            true,
            1,
            to,
            subject,
            true,
            format!("From: {from}\r\nContent-type: text/plain; charset=utf-8\r\n").as_str(),
            ""
        ),
        (
            empty,
            calls.len(),
            params.0.as_str(),
            params.1.as_str(),
            params.2.ends_with(" test.ERROR: Foo Bar  Baz [] []\n"),
            params.3.as_str(),
            params.4.as_str()
        )
    );
}

#[rstest]
fn testMessageSubjectFormatting() {
    let (calls, mailer) = new_native_mailer_handler(
        "to@example.org",
        "Alert: %level_name% %message%",
        "from@example.org",
    );
    mailer
        .handle(record_with(Level::Error, "Foo\nBar\r\n\r\nBaz"))
        .unwrap();
    assert_eq!(
        vec!["Alert: ERROR Foo Bar  Baz".to_owned()],
        calls
            .lock()
            .unwrap()
            .iter()
            .map(|call| call.1.clone())
            .collect::<Vec<_>>()
    );
}

#[rstest]
fn testMail() {
    let (calls, mailer) =
        new_native_mailer_handler("to@example.org", "subject", "from@example.org");
    mailer.add_parameter(&["foo"]);
    mailer
        .handle(get_record(Level::Error, "FooBarBaz"))
        .unwrap();
    let calls = calls.lock().unwrap();
    let params = &calls[0];
    assert_eq!(
        (1, "to@example.org", "subject", true, true, "foo"),
        (
            calls.len(),
            params.0.as_str(),
            params.1.as_str(),
            params.2.contains("FooBarBaz"),
            params.3.contains("From: from@example.org"),
            params.4.as_str()
        )
    );
}

/// The headers of the mail for a record at level ERROR.
fn mail_headers(
    formatter: SharedFormatter,
    content_type: Option<&str>,
    message: &'static str,
) -> String {
    let (calls, mailer) =
        new_native_mailer_handler("to@example.org", "subject", "from@example.org");
    mailer.set_formatter(formatter).unwrap();
    if let Some(content_type) = content_type {
        mailer.set_content_type(content_type).unwrap();
    }
    mailer.handle(get_record(Level::Error, message)).unwrap();
    let calls = calls.lock().unwrap();
    assert_eq!(1, calls.len());
    calls[0].3.clone()
}

#[test]
fn testPlainTextFormatterSendsPlainTextWhateverTheMessageStartsWith() {
    let headers = mail_headers(
        Arc::new(LineFormatter::new(Some("%message%\n%context%\n"), None)),
        None,
        r#"<a href="https://example.org/reset">Your password expired</a>"#,
    );
    assert!(headers.contains("Content-type: text/plain;"), "{headers}");
}

#[test]
fn testHtmlFormatterSendsHtml() {
    let headers = mail_headers(Arc::new(HtmlFormatter::default()), None, "plain message");
    assert!(headers.contains("Content-type: text/html;"), "{headers}");
}

#[test]
fn testLineFormatterWithHtmlFormatSendsHtml() {
    let headers = mail_headers(
        Arc::new(LineFormatter::new(Some("<p>%message%</p>\n"), None)),
        None,
        "plain message",
    );
    assert!(headers.contains("Content-type: text/html;"), "{headers}");
}

#[test]
fn testExplicitContentTypeWins() {
    let headers = mail_headers(
        Arc::new(LineFormatter::new(Some("%message%\n"), None)),
        Some("text/plain"),
        "<b>bold</b>",
    );
    assert!(headers.contains("Content-type: text/plain;"), "{headers}");
}
