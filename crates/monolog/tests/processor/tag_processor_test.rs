//! TagProcessorTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/TagProcessorTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_seldaek_monolog::processor::{ProcessorInterface, TagProcessor};

use crate::support::record;

/// `[1, 2, 3]`.
fn tags() -> PhpArray {
    PhpArray::list([1.into(), 2.into(), 3.into()])
}

/// `$record->extra['tags']` after processing a record.
fn processed_tags(processor: &TagProcessor) -> Value {
    processor
        .process(record())
        .unwrap()
        .extra
        .get(&"tags".into())
        .cloned()
        .unwrap_or_default()
}

#[test]
fn testProcessor() {
    let processor = TagProcessor::new(tags());
    assert!(processed_tags(&processor).identical(&Value::Array(tags())));
}

#[test]
fn testProcessorTagModification() {
    let processor = TagProcessor::new(tags());
    assert!(processed_tags(&processor).identical(&Value::Array(tags())));

    processor.set_tags(PhpArray::list(["a".into(), "b".into()]));
    assert!(
        processed_tags(&processor)
            .identical(&Value::Array(PhpArray::list(["a".into(), "b".into()])))
    );

    let mut added = PhpArray::list(["a".into(), "c".into()]);
    added.insert("foo", "bar".into());
    processor.add_tags(&added);
    let mut expected = PhpArray::list(["a".into(), "b".into(), "a".into(), "c".into()]);
    expected.insert("foo", "bar".into());
    assert!(processed_tags(&processor).identical(&Value::Array(expected)));
}
