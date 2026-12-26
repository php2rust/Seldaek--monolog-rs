//! AsMonologProcessorTest.php at monolog/monolog e371dd28.
//!
//! Upstream: monolog/monolog tests/Monolog/Attribute/AsMonologProcessorTest.php

use php2rs_seldaek_monolog::attribute::AsMonologProcessor;
use rstest::rstest;

type Fields<'a> = (
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
    Option<i64>,
);

#[rstest]
#[case::values(
    AsMonologProcessor::new(Some("channel"), Some("handler"), Some("method"), Some(-10)),
    (Some("channel"), Some("handler"), Some("method"), Some(-10))
)]
#[case::nulls(AsMonologProcessor::new(None, None, None, None), (None, None, None, None))]
fn test(#[case] attribute: AsMonologProcessor, #[case] expected: Fields<'_>) {
    assert_eq!(
        expected,
        (
            attribute.channel.as_deref(),
            attribute.handler.as_deref(),
            attribute.method.as_deref(),
            attribute.priority,
        )
    );
}
