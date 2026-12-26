//! ProcessIdProcessorTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/ProcessIdProcessorTest.php

use std::process;

use php2rs_compatibility_tools::value::Value;
use php2rs_seldaek_monolog::processor::{ProcessIdProcessor, ProcessorInterface};

use crate::support::record;

#[test]
fn testProcessor() {
    let record = ProcessIdProcessor.process(record()).unwrap();
    let Some(Value::Int(pid)) = record.extra.get(&"process_id".into()) else {
        panic!("process_id is not an int");
    };
    assert!(*pid > 0);
    assert_eq!(*pid, i64::from(process::id()));
}
