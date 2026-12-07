//! LoadAverageProcessorTest.php at monolog/monolog d7059e4c. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/LoadAverageProcessorTest.php

use monolog::processor::{LoadAverage, LoadAverageProcessor, ProcessorInterface};
use php_value::Value;

use crate::support::record;

#[test]
#[cfg_attr(windows, ignore = "PHP has no sys_getloadavg() on Windows")]
fn testProcessor() {
    let processor = LoadAverageProcessor::default();
    let record = processor.process(record()).unwrap();
    assert!(matches!(
        record.extra.get(&"load_average".into()),
        Some(Value::Float(_))
    ));
}

#[test]
fn testProcessorWithInvalidAvgSystemLoad() {
    let e = LoadAverage::try_from(3).unwrap_err();
    assert_eq!(e.class, "InvalidArgumentException");
    assert_eq!(e.message, "Invalid average system load: `3`");
}
