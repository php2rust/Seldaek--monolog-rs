//! SamplingHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/SamplingHandlerTest.php

use php2rs_seldaek_monolog::SharedHandler;
use php2rs_seldaek_monolog::handler::{HandlerInterface, SamplingHandler};

use crate::support::{record, test_handler};

#[test]
fn testHandle() {
    let test = test_handler();
    let handler = SamplingHandler::new(test.clone() as SharedHandler, 2);
    for _ in 0..10000 {
        handler.handle(record()).unwrap();
    }
    let count = test.get_records().len();
    assert!((4001..6000).contains(&count), "{count} records");
}
