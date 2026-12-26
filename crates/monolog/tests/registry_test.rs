//! RegistryTest.php at monolog/monolog e371dd28.
//!
//! The registry is global, so these tests hold one lock while they run
//! (PHPUnit runs them one after another). `Registry::test2()` goes
//! through PHP's `__callStatic()`; here it is `get_instance("test2")`.
//!
//! Upstream: monolog/monolog tests/Monolog/RegistryTest.php

#![expect(
    clippy::used_underscore_binding,
    reason = "the fixture's lock guard is held for the test, not read"
)]

use std::sync::{Mutex, MutexGuard};

use php2rs_seldaek_monolog::{Logger, LoggerRef, Registry, SharedMonologLogger, shared};
use rstest::{fixture, rstest};

/// The registry tests, one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

/// `setUp()`: `Registry::clear()`, under the lock.
#[fixture]
fn clean() -> MutexGuard<'static, ()> {
    let guard = SERIAL.lock().unwrap();
    Registry::clear();
    guard
}

fn logger(name: &str) -> SharedMonologLogger {
    shared(Logger::new(name))
}

/// A `hasLogger()` argument of the data provider: a logger of the
/// list by its position, or a name.
#[derive(Debug, Clone, Copy)]
enum Check {
    Logger(usize),
    Name(&'static str),
}

#[rstest]
#[case::only_instances(&[0], &[Check::Logger(0), Check::Logger(1)], &[true, false])]
#[case::only_names(&[0], &[Check::Name("test1"), Check::Name("test2")], &[true, false])]
#[case::mixed_case(
    &[0, 1],
    &[Check::Name("test1"), Check::Logger(1), Check::Name("test3"), Check::Logger(2)],
    &[true, true, false, false]
)]
fn testHasLogger(
    #[from(clean)] _clean: MutexGuard<'static, ()>,
    #[case] loggers_to_add: &[usize],
    #[case] loggers_to_check: &[Check],
    #[case] expected_result: &[bool],
) {
    let loggers = [logger("test1"), logger("test2"), logger("test3")];
    for &index in loggers_to_add {
        Registry::add_logger(loggers[index].clone(), None, false).unwrap();
    }
    let actual: Vec<bool> = loggers_to_check
        .iter()
        .map(|check| match *check {
            Check::Logger(index) => Registry::has_logger(&loggers[index]),
            Check::Name(name) => Registry::has_logger(name),
        })
        .collect();
    assert_eq!(expected_result, actual.as_slice());
}

#[rstest]
fn testClearClears(#[from(clean)] _clean: MutexGuard<'static, ()>) {
    Registry::add_logger(logger("test1"), Some("log"), false).unwrap();
    Registry::clear();
    let thrown = Registry::get_instance("log").unwrap_err();
    assert_eq!("InvalidArgumentException", thrown.class);
}

#[rstest]
#[case::instance(true)]
#[case::name(false)]
fn testRemovesLogger(#[from(clean)] _clean: MutexGuard<'static, ()>, #[case] by_instance: bool) {
    let logger1 = logger("test1");
    Registry::add_logger(logger1.clone(), None, false).unwrap();
    let remove = if by_instance {
        LoggerRef::Instance(&logger1)
    } else {
        LoggerRef::Name("test1")
    };
    Registry::remove_logger(remove);
    let thrown = Registry::get_instance(logger1.get_name()).unwrap_err();
    assert_eq!("InvalidArgumentException", thrown.class);
}

#[rstest]
fn testGetsSameLogger(#[from(clean)] _clean: MutexGuard<'static, ()>) {
    let logger1 = logger("test1");
    let logger2 = logger("test2");
    Registry::add_logger(logger1.clone(), Some("test1"), false).unwrap();
    Registry::add_logger(logger2.clone(), None, false).unwrap();
    assert_eq!(
        (true, true),
        (
            SharedMonologLogger::ptr_eq(&logger1, &Registry::get_instance("test1").unwrap()),
            SharedMonologLogger::ptr_eq(&logger2, &Registry::get_instance("test2").unwrap()),
        )
    );
}

#[rstest]
fn testFailsOnNonExistentLogger(#[from(clean)] _clean: MutexGuard<'static, ()>) {
    let thrown = Registry::get_instance("test1").unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException",
            "Requested \"test1\" logger instance is not in the registry"
        ),
        (thrown.class.as_str(), thrown.message.to_string().as_str())
    );
}

#[rstest]
fn testReplacesLogger(#[from(clean)] _clean: MutexGuard<'static, ()>) {
    let log1 = logger("test1");
    let log2 = logger("test2");
    Registry::add_logger(log1, Some("log"), false).unwrap();
    Registry::add_logger(log2.clone(), Some("log"), true).unwrap();
    assert!(SharedMonologLogger::ptr_eq(
        &log2,
        &Registry::get_instance("log").unwrap()
    ));
}

#[rstest]
fn testFailsOnUnspecifiedReplacement(#[from(clean)] _clean: MutexGuard<'static, ()>) {
    let log1 = logger("test1");
    let log2 = logger("test2");
    Registry::add_logger(log1, Some("log"), false).unwrap();
    let thrown = Registry::add_logger(log2, Some("log"), false).unwrap_err();
    assert_eq!(
        (
            "InvalidArgumentException",
            "Logger with the given name already exists"
        ),
        (thrown.class.as_str(), thrown.message.to_string().as_str())
    );
}
