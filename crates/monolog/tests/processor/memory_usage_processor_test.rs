//! MemoryUsageProcessorTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/MemoryUsageProcessorTest.php

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::Value;
use php2rs_seldaek_monolog::processor::{MemoryUsage, MemoryUsageProcessor, ProcessorInterface};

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
