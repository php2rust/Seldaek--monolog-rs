//! BrowserConsoleHandlerTest.php at monolog/monolog d7059e4c. The
//! records are process-wide, so the tests run one at a time.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/BrowserConsoleHandlerTest.php

#![expect(
    clippy::used_underscore_binding,
    reason = "the fixture's lock guard is held for the test, not read"
)]

use std::sync::{Arc, Mutex, MutexGuard};

use monolog::Level;
use monolog::handler::{BrowserConsoleHandler, FormattableHandlerInterface, HandlerInterface};
use php_value::{Key, PhpArray};
use rstest::{fixture, rstest};

use super::web_support::RecordingRequest;
use crate::support::{IdentityFormatter, Record, get_record, record_with};

/// The browser console tests, one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

/// `setUp()`: `BrowserConsoleHandler::resetStatic()`, under the lock.
#[fixture]
fn serial() -> MutexGuard<'static, ()> {
    let guard = SERIAL.lock().unwrap();
    BrowserConsoleHandler::reset_static();
    guard
}

fn handler() -> BrowserConsoleHandler {
    let handler = BrowserConsoleHandler::new(Level::Debug, true).unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler
}

/// `generateScript()`.
fn generate_script() -> String {
    BrowserConsoleHandler::generate_script().unwrap()
}

/// The script around `lines`.
fn script(lines: &str) -> String {
    format!("(function (c) {{if (c && c.groupCollapsed) {{\n{lines}\n}}}})(console);")
}

#[rstest]
#[case::styling(
    "foo[[bar]]{color: red}",
    r#"c.debug("%cfoo%cbar%c", "font-weight: normal", "color: red", "font-weight: normal");"#
)]
#[case::styling_multiple(
    "foo[[bar]]{color: red}[[baz]]{color: blue}",
    r#"c.debug("%cfoo%cbar%c%cbaz%c", "font-weight: normal", "color: red", "font-weight: normal", "color: blue", "font-weight: normal");"#
)]
#[case::escaping(
    "[foo] [[\"bar\n[baz]\"]]{color: red}",
    r#"c.debug("%c[foo] %c\"bar\n[baz]\"%c", "font-weight: normal", "color: red", "font-weight: normal");"#
)]
#[case::escapes_script_end_tag_in_message(
    "Search for </script><script>alert(document.domain)</script> completed",
    r#"c.debug("%cSearch for \u003C/script\u003E\u003Cscript\u003Ealert(document.domain)\u003C/script\u003E completed", "font-weight: normal");"#
)]
#[case::escapes_html_comment_script_open_in_message(
    // this one needs no slash at all, it puts the HTML tokenizer in script
    // data double escaped state where the handler's own </script> no
    // longer closes the element
    "<!--<script>",
    r#"c.debug("%c\u003C!--\u003Cscript\u003E", "font-weight: normal");"#
)]
#[case::escapes_carriage_return("foo\r\nbar", r#"c.debug("%cfoo\r\nbar", "font-weight: normal");"#)]
#[case::escapes_line_separators(
    // U+2028/U+2029 are JS line terminators, a raw one ends the string literal
    "foo\u{2028}bar\u{2029}baz",
    r#"c.debug("%cfoo\u2028bar\u2029baz", "font-weight: normal");"#
)]
fn testStyling(
    #[from(serial)] _serial: MutexGuard<'static, ()>,
    #[case] message: &str,
    #[case] line: &str,
) {
    let handler = handler();
    handler.handle(record_with(Level::Debug, message)).unwrap();

    assert_eq!(script(line), generate_script());
}

#[rstest]
fn testAutolabel(#[from(serial)] _serial: MutexGuard<'static, ()>) {
    let handler = handler();
    handler
        .handle(get_record(Level::Debug, "[[foo]]{macro: autolabel}"))
        .unwrap();
    handler
        .handle(get_record(Level::Debug, "[[bar]]{macro: autolabel}"))
        .unwrap();
    handler
        .handle(get_record(Level::Debug, "[[foo]]{macro: autolabel}"))
        .unwrap();

    let expected = script(concat!(
        r#"c.debug("%c%cfoo%c", "font-weight: normal", "background-color: blue; color: white; border-radius: 3px; padding: 0 2px 0 2px", "font-weight: normal");"#,
        "\n",
        r#"c.debug("%c%cbar%c", "font-weight: normal", "background-color: green; color: white; border-radius: 3px; padding: 0 2px 0 2px", "font-weight: normal");"#,
        "\n",
        r#"c.debug("%c%cfoo%c", "font-weight: normal", "background-color: blue; color: white; border-radius: 3px; padding: 0 2px 0 2px", "font-weight: normal");"#,
    ));
    assert_eq!(expected, generate_script());
}

fn context(pairs: &[(Key, &str)]) -> PhpArray {
    let mut context = PhpArray::new();
    for (key, value) in pairs {
        context.insert(key.clone(), (*value).into());
    }
    context
}

#[rstest]
#[case::context(
    context(&[("foo".into(), "bar"), (0.into(), "oop")]),
    concat!(
        r#"c.groupCollapsed("%ctest", "font-weight: normal");"#, "\n",
        r#"c.log("%c%s", "font-weight: bold", "Context");"#, "\n",
        r#"c.log("%s: %o", "foo", "bar");"#, "\n",
        r#"c.log("%s: %o", "0", "oop");"#, "\n",
        "c.groupEnd();",
    )
)]
#[case::escapes_script_end_tag_in_context(
    context(&[("q".into(), "</script><!--<script>")]),
    concat!(
        r#"c.groupCollapsed("%ctest", "font-weight: normal");"#, "\n",
        r#"c.log("%c%s", "font-weight: bold", "Context");"#, "\n",
        r#"c.log("%s: %o", "q", "\u003C/script\u003E\u003C!--\u003Cscript\u003E");"#, "\n",
        "c.groupEnd();",
    )
)]
fn testContext(
    #[from(serial)] _serial: MutexGuard<'static, ()>,
    #[case] context: PhpArray,
    #[case] lines: &str,
) {
    let handler = handler();
    handler
        .handle(
            Record {
                level: Level::Debug,
                context,
                ..Record::default()
            }
            .build(),
        )
        .unwrap();

    assert_eq!(script(lines), generate_script());
}

#[rstest]
fn testConcurrentHandlers(#[from(serial)] _serial: MutexGuard<'static, ()>) {
    let handler1 = handler();
    let handler2 = handler();

    handler1.handle(get_record(Level::Debug, "test1")).unwrap();
    handler2.handle(get_record(Level::Debug, "test2")).unwrap();
    handler1.handle(get_record(Level::Debug, "test3")).unwrap();
    handler2.handle(get_record(Level::Debug, "test4")).unwrap();

    let expected = script(concat!(
        r#"c.debug("%ctest1", "font-weight: normal");"#,
        "\n",
        r#"c.debug("%ctest2", "font-weight: normal");"#,
        "\n",
        r#"c.debug("%ctest3", "font-weight: normal");"#,
        "\n",
        r#"c.debug("%ctest4", "font-weight: normal");"#,
    ));
    assert_eq!(expected, generate_script());
}

#[rstest]
fn testGeneratedScriptContainsNoAngleBracket(#[from(serial)] _serial: MutexGuard<'static, ()>) {
    let handler = handler();

    let payload = "</script><!--<script>";
    handler
        .handle(
            Record {
                level: Level::Debug,
                message: "</script><!--<script> [[</script><!--<script>]]{color: red}",
                context: context(&[("q".into(), payload)]),
                ..Record::default()
            }
            .build(),
        )
        .unwrap();

    // no literal < can reach the output, so the HTML tokenizer never leaves
    // script data state and only the handler's own </script> can close the
    // element
    assert!(!generate_script().contains('<'));
}

/// `send()` (no upstream test): a `<script>` element for HTML, the bare
/// script for JavaScript, nothing for other content types.
#[rstest]
#[case::no_content_type(&[], "<script>")]
#[case::html(&["Content-Type: text/html; charset=UTF-8"], "<script>")]
#[case::javascript(&["content-type: application/javascript"], "(function")]
#[case::json(&["Content-Type: application/json"], "")]
fn send(
    #[from(serial)] _serial: MutexGuard<'static, ()>,
    #[case] response_headers: &[&str],
    #[case] prefix: &str,
) {
    let handler = handler();
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    let request = RecordingRequest {
        response_headers: response_headers.iter().map(|h| (*h).to_owned()).collect(),
        ..RecordingRequest::default()
    };

    BrowserConsoleHandler::send(&request).unwrap();

    let output = String::from_utf8(request.output.into_inner().unwrap()).unwrap();
    assert_eq!(
        (true, prefix.is_empty()),
        (output.starts_with(prefix), output.is_empty())
    );
}
