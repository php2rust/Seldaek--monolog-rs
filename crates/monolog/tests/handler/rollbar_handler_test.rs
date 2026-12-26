//! RollbarHandlerTest.php at monolog/monolog e371dd28. The mocked
//! `RollbarLogger` is a test logger that keeps the arguments of its last
//! `log()` call.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/RollbarHandlerTest.php

use std::ptr;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{HandlerInterface, RollbarHandler, RollbarLogger};
use php2rs_seldaek_monolog::throwable::ThrowableObject;
use rstest::{fixture, rstest};

use crate::support::{Record, array};

/// `$this->reportedExceptionArguments`: the `log()` arguments, named as
/// the mock's callback names them (`exception`, `context`, `payload`).
#[derive(Debug, Clone)]
struct Reported {
    exception: String,
    context: Value,
    payload: PhpArray,
}

/// `setupRollbarLoggerMock()`.
#[derive(Debug, Default, Clone)]
struct MockRollbarLogger {
    reported: Arc<Mutex<Option<Reported>>>,
}

impl RollbarLogger for MockRollbarLogger {
    fn log(&self, level: &str, to_log: &Value, context: &PhpArray) -> Result<(), Thrown> {
        *self.reported.lock().unwrap() = Some(Reported {
            exception: level.to_owned(),
            context: to_log.clone(),
            payload: context.clone(),
        });
        Ok(())
    }

    fn flush(&self) -> Result<(), Thrown> {
        Ok(())
    }
}

#[fixture]
fn rollbar_logger() -> MockRollbarLogger {
    MockRollbarLogger::default()
}

/// `createHandler()`.
fn create_handler(rollbar_logger: &MockRollbarLogger) -> RollbarHandler {
    RollbarHandler::new(Box::new(rollbar_logger.clone()), Level::Debug, true).unwrap()
}

/// When reporting exceptions to Rollbar the level has to be set in the
/// payload data.
#[rstest]
fn testExceptionLogLevel(rollbar_logger: MockRollbarLogger) {
    let handler = create_handler(&rollbar_logger);
    let e = ThrowableObject::new(Thrown::new("Exception", "", 0)).object();

    handler
        .handle(
            Record {
                level: Level::Debug,
                context: array([("exception", e.clone())]),
                ..Record::default()
            }
            .build(),
        )
        .unwrap();

    let reported = rollbar_logger.reported.lock().unwrap().clone().unwrap();
    assert_eq!(
        (
            reported.payload.get(&Key::from("level")),
            ThrowableObject::of(&reported.context).map(ptr::from_ref),
            reported.exception.as_str(),
        ),
        (
            Some(&Value::from("debug")),
            ThrowableObject::of(&e).map(ptr::from_ref),
            "debug",
        )
    );
}
