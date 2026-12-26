//! SymfonyMailerHandlerTest.php at monolog/monolog e371dd28. The
//! mailer mock keeps the emails it is given. PHP's identity check on
//! the email (`$value === $expectedMessage`) has no Rust equivalent: the
//! handler gets the callback's email by value, so the test checks its
//! subject.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/SymfonyMailerHandlerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{
    Email, EmailBody, EmailCallback, EmailTemplate, HandlerInterface, MailerInterface,
    SharedMailer, SymfonyMailerHandler,
};
use rstest::{fixture, rstest};

use crate::support::get_record;

/// `$this->mailer`: a `MailerInterface` mock.
#[derive(Debug, Default)]
struct MockMailer {
    sent: Mutex<Vec<Email>>,
}

impl MailerInterface for MockMailer {
    fn send(&self, email: Email) -> Result<(), Thrown> {
        self.sent.lock().unwrap().push(email);
        Ok(())
    }
}

/// `setUp()`.
#[fixture]
fn mailer() -> Arc<MockMailer> {
    Arc::new(MockMailer::default())
}

fn subjects(mailer: &MockMailer) -> Vec<Option<String>> {
    mailer
        .sent
        .lock()
        .unwrap()
        .iter()
        .map(|email| email.get_subject().map(str::to_owned))
        .collect()
}

#[rstest]
fn testMessageCreationIsLazyWhenUsingCallback(mailer: Arc<MockMailer>) {
    let callback: EmailCallback = Arc::new(|_, _| {
        Err(Thrown::new(
            "RuntimeException",
            "Email creation callback should not have been called in this test",
            0,
        ))
    });
    let shared: SharedMailer = mailer.clone();
    let handler =
        SymfonyMailerHandler::with_defaults(shared, EmailTemplate::Callback(callback)).unwrap();

    let records = vec![
        get_record(Level::Debug, "test"),
        get_record(Level::Info, "test"),
    ];
    handler.handle_batch(records).unwrap();

    assert!(mailer.sent.lock().unwrap().is_empty());
}

#[rstest]
fn testMessageCanBeCustomizedGivenLoggedData(mailer: Arc<MockMailer>) {
    // Callback dynamically changes subject based on number of logged records
    let callback: EmailCallback = Arc::new(|_, records| {
        let subject = if records.is_empty() {
            "Normal"
        } else {
            "Emergency"
        };
        Ok(Email::default().subject(subject))
    });
    let shared: SharedMailer = mailer.clone();
    let handler =
        SymfonyMailerHandler::with_defaults(shared, EmailTemplate::Callback(callback)).unwrap();

    // Logging 1 record makes this an Emergency
    let records = vec![get_record(Level::Emergency, "test")];
    handler.handle_batch(records).unwrap();

    assert_eq!(vec![Some("Emergency".to_owned())], subjects(&mailer));
}

#[rstest]
fn testMessageSubjectFormatting(mailer: Arc<MockMailer>) {
    // Wire Mailer to expect a specific Email with a customized Subject
    let message_template = Email::default().subject("Alert: %level_name% %message%");
    let shared: SharedMailer = mailer.clone();
    let handler =
        SymfonyMailerHandler::with_defaults(shared, EmailTemplate::Email(message_template))
            .unwrap();

    let records = vec![get_record(Level::Emergency, "test")];
    handler.handle_batch(records).unwrap();

    assert_eq!(
        vec![Some("Alert: EMERGENCY test".to_owned())],
        subjects(&mailer)
    );
}

/// `buildMessage()` (no upstream test): the HTML formatter's content is
/// an HTML body, and the email gets a date; the lettre message has the
/// subject.
#[rstest]
fn build_message_to_lettre(mailer: Arc<MockMailer>) {
    let template = Email::new(
        lettre::Message::builder()
            .from("from@example.org".parse().unwrap())
            .to("to@example.org".parse().unwrap()),
    )
    .subject("Alert: %message%");
    let shared: SharedMailer = mailer.clone();
    let handler =
        SymfonyMailerHandler::with_defaults(shared, EmailTemplate::Email(template)).unwrap();
    handler.handle(get_record(Level::Error, "boom")).unwrap();

    let email = mailer.sent.lock().unwrap().remove(0);
    let formatted = String::from_utf8(email.to_message().unwrap().formatted()).unwrap();
    assert_eq!(
        (true, true, true),
        (
            matches!(email.get_body(), Some(EmailBody::Html(_))),
            email.get_date().is_some(),
            formatted.contains("Subject: Alert: boom")
        )
    );
}
