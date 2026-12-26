//! HostnameProcessorTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/HostnameProcessorTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_seldaek_monolog::processor::{HostnameProcessor, ProcessorInterface};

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
