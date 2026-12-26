//! UidProcessorTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/UidProcessorTest.php

use php2rs_seldaek_monolog::processor::{ProcessorInterface, UidProcessor};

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
