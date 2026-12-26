//! GitProcessorTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/GitProcessorTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::processor::{GitProcessor, ProcessorInterface};

use crate::support::record;

#[test]
fn testProcessor() {
    let processor = GitProcessor::default();
    let record = processor.process(record()).unwrap();
    let git = record.extra.get(&"git".into()).and_then(Value::as_array);
    assert!(git.is_some());
    let branch = git.and_then(|git| git.get(&"branch".into()));
    assert!(!matches!(branch, Some(Value::Array(_))));
}

#[test]
fn testProcessorWithLevel() {
    let processor = GitProcessor::new(Level::Error).unwrap();
    let record = processor.process(record()).unwrap();
    assert!(!record.extra.contains_key(&"git".into()));
}
