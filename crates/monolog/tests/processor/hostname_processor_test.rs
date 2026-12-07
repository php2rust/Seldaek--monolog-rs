//! HostnameProcessorTest.php at monolog/monolog d7059e4c. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/HostnameProcessorTest.php

use monolog::processor::{HostnameProcessor, ProcessorInterface};
use php_value::Value;

use crate::support::record;

#[test]
fn testProcessor() {
    let processor = HostnameProcessor::new();
    let record = processor.process(record()).unwrap();
    let hostname = record.extra.get(&"hostname".into());
    let Some(Value::String(hostname)) = hostname else {
        panic!("hostname is not a string: {hostname:?}");
    };
    assert!(!hostname.is_empty());
    assert_eq!(
        hostname.as_bytes(),
        gethostname::gethostname().to_string_lossy().as_bytes()
    );
}
