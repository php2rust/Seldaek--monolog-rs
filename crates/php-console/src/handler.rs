//! `PhpConsole\Handler`: sends the errors, the uncaught exceptions and
//! the debug data of a program to the client.
//!
//! Errors come from the `error_handler` module of
//! `php2rs-compatibility-tools`, in which every port raises its errors.
//! An error there has no file and line, so only a caller of
//! [`Handler::handle_error`] can give them.
//!
//! Rust has no uncaught exceptions. [`set_exception_handler`] keeps PHP's
//! handler, and the program gives it the error that ends the program
//! ([`uncaught_exception`]). There are no shutdown functions either: the
//! program calls [`Handler::check_fatal_error_on_shut_down`] and
//! [`Connector::on_shut_down`] when it ends. The `display_errors` setting
//! has no equivalent, as no port prints errors.
//!
//! The handler and the exception handlers belong to the thread, as
//! `error_handler`'s handlers do.
//!
//! Upstream: php-console/php-console src/PhpConsole/Handler.php

#![expect(
    clippy::disallowed_types,
    reason = "the handler is shared by its caller and the handler stacks, as PHP shares the object"
)]

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use php2rs_compatibility_tools::value::error_handler::{
    E_ALL, Error, Handler as ErrorsHandler, error_get_last, error_reporting, set_error_handler,
    set_error_reporting,
};
use php2rs_compatibility_tools::value::{Thrown, Value};

use crate::connector::{Connector, SharedConnector, exception};
use crate::dispatcher::IgnoreTraceCalls;
use crate::psr_logger::error_object;

/// `ERRORS_RECURSION_LIMIT`: how deep errors can occur in the handling of
/// errors before the handler ignores them.
pub const ERRORS_RECURSION_LIMIT: u32 = 3;

/// `E_STRICT`, which PHP 8.4 leaves out of `E_ALL`.
const E_STRICT: i64 = 2048;

/// An exception handler: `fn(Throwable $exception)`.
pub type ExceptionsHandler = Rc<dyn Fn(&Value) -> Result<(), Thrown>>;

thread_local! {
    /// `Handler::$instance`.
    static INSTANCE: RefCell<Option<Handler>> = const { RefCell::new(None) };
    /// What `set_exception_handler()` installed, last on top.
    static EXCEPTION_HANDLERS: RefCell<Vec<Option<ExceptionsHandler>>> =
        const { RefCell::new(Vec::new()) };
}

/// `set_exception_handler($callback)`: the handler it replaces.
pub fn set_exception_handler(handler: Option<ExceptionsHandler>) -> Option<ExceptionsHandler> {
    EXCEPTION_HANDLERS.with_borrow_mut(|handlers| {
        let previous = handlers.last().cloned().flatten();
        handlers.push(handler);
        previous
    })
}

/// `restore_exception_handler()`.
pub fn restore_exception_handler() {
    // Dropped after the borrow: a handler may own anything.
    drop(EXCEPTION_HANDLERS.with_borrow_mut(Vec::pop));
}

/// What PHP does with an exception that nothing catches: the current
/// exception handler gets it. `false` when there is no handler.
pub fn uncaught_exception(exception: &Value) -> Result<bool, Thrown> {
    let handler = EXCEPTION_HANDLERS.with_borrow(|handlers| handlers.last().cloned().flatten());
    handler.map_or(Ok(false), |handler| handler(exception).map(|()| true))
}

/// The handler's properties.
struct State {
    connector: SharedConnector,
    is_started: Cell<bool>,
    errors_handler_level: Cell<i64>,
    handle_errors: Cell<bool>,
    handle_exceptions: Cell<bool>,
    call_old_handlers: Cell<bool>,
    old_errors_handler: RefCell<Option<ErrorsHandler>>,
    old_exceptions_handler: RefCell<Option<ExceptionsHandler>>,
    recursive_handling_level: Cell<u32>,
}

/// `Handler`. Clones are the same handler.
#[derive(Clone)]
pub struct Handler(Rc<State>);

impl fmt::Debug for Handler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Handler")
            .field("is_started", &self.0.is_started)
            .finish_non_exhaustive()
    }
}

impl Handler {
    /// A handler for `connector`. PHP's constructor is protected, and
    /// takes `Connector::getInstance()`.
    pub fn new(connector: SharedConnector) -> Self {
        Self(Rc::new(State {
            connector,
            is_started: Cell::new(false),
            errors_handler_level: Cell::new(0),
            handle_errors: Cell::new(true),
            handle_exceptions: Cell::new(true),
            call_old_handlers: Cell::new(true),
            old_errors_handler: RefCell::new(None),
            old_exceptions_handler: RefCell::new(None),
            recursive_handling_level: Cell::new(0),
        }))
    }

    /// `getInstance()`: the handler of the thread.
    pub fn get_instance() -> Result<Self, Thrown> {
        if let Some(handler) = INSTANCE.with_borrow(Clone::clone) {
            return Ok(handler);
        }
        let handler = Self::new(Connector::get_instance()?);
        INSTANCE.set(Some(handler.clone()));
        Ok(handler)
    }

    /// Makes `handler` the one `getInstance()` gives.
    pub fn set_instance(handler: Option<Self>) {
        // Dropped after the borrow: a handler may own anything.
        drop(INSTANCE.replace(handler));
    }

    /// `===`: whether both are the same handler.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    /// `start()`: starts the errors and exceptions handlers.
    pub fn start(&self) -> Result<(), Thrown> {
        if self.is_started() {
            return Err(exception(
                "PhpConsole\\Handler is already started, use PhpConsole\\Handler::getInstance()->isStarted() to check it.",
            ));
        }
        self.0.is_started.set(true);
        if self.0.handle_errors.get() {
            self.init_errors_handler();
        }
        if self.0.handle_exceptions.get() {
            self.init_exceptions_handler();
        }
        Ok(())
    }

    /// `checkIsCalledBeforeStart()`.
    fn check_is_called_before_start(&self) -> Result<(), Thrown> {
        if self.is_started() {
            return Err(exception(
                "This method can be called only before PhpConsole\\Handler::start()",
            ));
        }
        Ok(())
    }

    /// `setHandleErrors($isEnabled)`.
    pub fn set_handle_errors(&self, is_enabled: bool) -> Result<(), Thrown> {
        self.check_is_called_before_start()?;
        self.0.handle_errors.set(is_enabled);
        Ok(())
    }

    /// `setHandleExceptions($isEnabled)`.
    pub fn set_handle_exceptions(&self, is_enabled: bool) -> Result<(), Thrown> {
        self.check_is_called_before_start()?;
        self.0.handle_exceptions.set(is_enabled);
        Ok(())
    }

    /// `setCallOldHandlers($isEnabled)`: whether the handlers that this
    /// one replaced are called after it.
    pub fn set_call_old_handlers(&self, is_enabled: bool) {
        self.0.call_old_handlers.set(is_enabled);
    }

    /// `getConnector()`.
    pub fn get_connector(&self) -> &SharedConnector {
        &self.0.connector
    }

    /// `isStarted()`.
    pub fn is_started(&self) -> bool {
        self.0.is_started.get()
    }

    /// `initExceptionsHandler()`.
    fn init_exceptions_handler(&self) {
        let this = self.clone();
        let old = set_exception_handler(Some(Rc::new(move |exception| {
            this.handle_exception(exception);
            Ok(())
        })));
        self.0.old_exceptions_handler.replace(old);
    }

    /// `setErrorsHandlerLevel($level)`: the levels of the errors to
    /// handle; the old handler gets only these too.
    pub fn set_errors_handler_level(&self, level: i64) -> Result<(), Thrown> {
        self.check_is_called_before_start()?;
        self.0.errors_handler_level.set(level);
        Ok(())
    }

    /// `initErrorsHandler()`.
    fn init_errors_handler(&self) {
        let level = self.0.errors_handler_level.get();
        set_error_reporting(if level == 0 { E_ALL | E_STRICT } else { level });
        let this = self.clone();
        let old = set_error_handler(
            Some(ErrorsHandler::new(move |error| {
                this.handle_error(error, None, None, &IgnoreTraceCalls::default())?;
                // PHP takes a handler's null for a handled error.
                Ok(true)
            })),
            E_ALL,
        );
        self.0.old_errors_handler.replace(old);
        self.0.connector.register_flush_on_shut_down();
    }

    /// `checkFatalErrorOnShutDown()`: the last error that no handler
    /// handled. The program calls it when it ends, before
    /// [`Connector::on_shut_down`].
    pub fn check_fatal_error_on_shut_down(&self) -> Result<(), Thrown> {
        let Some(error) = error_get_last() else {
            return Ok(());
        };
        self.set_call_old_handlers(false);
        self.handle_error(&error, None, None, &IgnoreTraceCalls::Number(1))
    }

    /// `handleError($code, $text, $file, $line, $context,
    /// $ignoreTraceCalls)`; PHP 8 gives no context. The error is what the
    /// old handler throws.
    pub fn handle_error(
        &self,
        error: &Error,
        file: Option<&str>,
        line: Option<i64>,
        ignore_trace_calls: &IgnoreTraceCalls,
    ) -> Result<(), Thrown> {
        let code = error.level.constant();
        let level = self.0.errors_handler_level.get();
        if !self.is_started()
            || error_reporting() == 0
            || self.is_handling_disabled()
            || (level != 0 && code & level == 0)
        {
            return Ok(());
        }
        self.on_handling_start();
        self.0.connector.get_errors_dispatcher().dispatch_error(
            &Value::Int(code),
            &Value::String(error.message.clone()),
            file,
            line,
            &one_more(ignore_trace_calls),
        );
        let old = self.0.old_errors_handler.borrow().clone();
        if let Some(old) = old
            && self.0.call_old_handlers.get()
        {
            old.call(error)?;
        }
        self.on_handling_complete();
        Ok(())
    }

    /// `onHandlingStart()`.
    fn on_handling_start(&self) {
        let level = &self.0.recursive_handling_level;
        level.set(level.get() + 1);
    }

    /// `onHandlingComplete()`.
    fn on_handling_complete(&self) {
        let level = &self.0.recursive_handling_level;
        level.set(level.get().saturating_sub(1));
    }

    /// `isHandlingDisabled()`.
    fn is_handling_disabled(&self) -> bool {
        self.0.recursive_handling_level.get() >= ERRORS_RECURSION_LIMIT
    }

    /// `handleException($exception)`: what the old handler throws is
    /// handled as well.
    pub fn handle_exception(&self, exception: &Value) {
        if !self.is_started() || self.is_handling_disabled() {
            return;
        }
        self.on_handling_start();
        self.0
            .connector
            .get_errors_dispatcher()
            .dispatch_exception(exception);
        let old = self.0.old_exceptions_handler.borrow().clone();
        if let Some(old) = old
            && self.0.call_old_handlers.get()
            && let Err(internal) = old(exception)
        {
            self.handle_exception(&error_object(&internal));
        }
        self.on_handling_complete();
    }

    /// `debug($data, $tags, $ignoreTraceCalls)`.
    pub fn debug(&self, data: &Value, tags: &Value, ignore_trace_calls: &IgnoreTraceCalls) {
        let connector = &self.0.connector;
        if connector.is_active_client() {
            connector.get_debug_dispatcher().dispatch_debug(
                data,
                tags,
                &one_more(ignore_trace_calls),
            );
        }
    }
}

/// `is_numeric($ignoreTraceCalls) ? $ignoreTraceCalls + 1 :
/// $ignoreTraceCalls`.
fn one_more(ignore_trace_calls: &IgnoreTraceCalls) -> IgnoreTraceCalls {
    match ignore_trace_calls {
        IgnoreTraceCalls::Number(number) => IgnoreTraceCalls::Number(number + 1),
        other => other.clone(),
    }
}
