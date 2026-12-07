//! UidProcessorTest.php at monolog/monolog d7059e4c. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/UidProcessorTest.php

use monolog::processor::{ProcessorInterface, UidProcessor};

use crate::support::record;

#[test]
fn testProcessor() {
    let processor = UidProcessor::new(7).unwrap();
    let record = processor.process(record()).unwrap();
    assert!(record.extra.contains_key(&"uid".into()));
}

#[test]
fn testGetUid() {
    let processor = UidProcessor::new(10).unwrap();
    assert_eq!(processor.get_uid().len(), 10);
}
