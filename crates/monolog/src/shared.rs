//! Shared handles. PHP objects are handles: a handler given to two
//! loggers, or kept by a test after it is pushed, is one object. Here
//! that is an [`Arc`]; this module is the one place that names it.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, MutexGuard};

use crate::formatter::FormatterInterface;
use crate::handler::HandlerInterface;
use crate::processor::ProcessorInterface;

/// A handler, shared as PHP shares the object.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP handler object is a handle: the logger and its caller hold the same one"
)]
pub type SharedHandler = Arc<dyn HandlerInterface>;

/// A formatter, shared as PHP shares the object.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP formatter object is a handle: a handler and its caller hold the same one"
)]
pub type SharedFormatter = Arc<dyn FormatterInterface>;

/// A processor (a PHP callable), shared as PHP shares the object.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP processor object is a handle: a logger and its caller hold the same one"
)]
pub type SharedProcessor = Arc<dyn ProcessorInterface>;

/// A new shared handle on `value`. Unsize it to a trait object at the
/// call site: `let h: SharedHandler = shared(TestHandler::new());`.
#[expect(
    clippy::disallowed_types,
    reason = "PHP objects are handles; see the module documentation"
)]
pub fn shared<T>(value: T) -> Arc<T> {
    Arc::new(value)
}

/// Locks `mutex`. A poisoned lock means another thread panicked while it
/// held the state; that panic goes on here (guide: handling poison).
#[expect(
    clippy::expect_used,
    reason = "guide #handling-poison: a poisoned lock propagates the other thread's panic"
)]
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .expect("a thread panicked while it held a Monolog lock")
}
