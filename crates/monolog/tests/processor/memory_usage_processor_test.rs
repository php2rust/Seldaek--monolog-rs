//! MemoryUsageProcessorTest.php at monolog/monolog d7059e4c. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/MemoryUsageProcessorTest.php

use monolog::processor::{MemoryUsage, MemoryUsageProcessor, ProcessorInterface};
use php_regex::Pcre;
use php_value::Value;

use crate::support::record;

#[test]
fn testProcessor() {
    let processor = MemoryUsageProcessor::default();
    let record = processor.process(record()).unwrap();
    let Some(Value::String(usage)) = record.extra.get(&"memory_usage".into()) else {
        panic!("no memory_usage");
    };
    let pattern = Pcre::new(b"#[0-9.]+ (M|K)?B$#").unwrap();
    assert!(pattern.is_match(usage.as_bytes()).unwrap());
}

#[test]
fn testProcessorWithoutFormatting() {
    let processor = MemoryUsageProcessor(MemoryUsage {
        real_usage: true,
        use_formatting: false,
    });
    let record = processor.process(record()).unwrap();
    let Some(Value::Int(usage)) = record.extra.get(&"memory_usage".into()) else {
        panic!("memory_usage is not an int");
    };
    assert!(*usage > 0);
}
