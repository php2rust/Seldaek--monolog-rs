//! HtmlFormatterTest.php at monolog/monolog 3.14.0. A record message is a
//! Rust `String`, so the text in ISO-8859-1 is in the context only.
//!
//! Upstream: monolog/monolog tests/Monolog/Formatter/HtmlFormatterTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, ops};
use php2rs_seldaek_monolog::formatter::{FormatterInterface, HtmlFormatter};

use crate::support::{Record, array};

fn format(record: Record) -> String {
    let output = HtmlFormatter::new(Some("Y-m-d"))
        .format(&record.build())
        .unwrap();
    ops::to_string(&output)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn testKeepsTextContainingInvalidUtf8() {
    // "café" in ISO-8859-1, which htmlspecialchars() turns into an empty
    // string unless told otherwise
    let mut context = PhpArray::new();
    context.insert(
        Key::from(PhpString::from(b"caf\xE9".to_vec())),
        PhpString::from(b"caf\xE9 <menu>.csv".to_vec()).into(),
    );
    let output = format(Record {
        message: "import of <menu> failed",
        context,
        ..Record::default()
    });

    for expected in [
        "<pre>import of &lt;menu&gt; failed</pre>",
        "caf\u{FFFD}:</th>",
        "<pre>caf\u{FFFD} &lt;menu&gt;.csv</pre>",
    ] {
        assert!(output.contains(expected), "{expected} in {output}");
    }
}

#[test]
fn testFormatsNonFiniteFloatsLikeTheOtherFormatters() {
    let output = format(Record {
        context: array([("ratio", Value::Float(f64::NAN))]),
        extra: array([("limit", Value::Float(f64::NEG_INFINITY))]),
        ..Record::default()
    });

    assert!(output.contains("<pre>NaN</pre>"), "{output}");
    assert!(output.contains("<pre>-INF</pre>"), "{output}");
}
