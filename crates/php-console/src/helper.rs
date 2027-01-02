//! `PhpConsole\Helper` (and its alias `PC`): short static debug calls,
//! like `PC::debug($var, 'ta.g.s')`, on a registered connector.
//!
//! PHP's `__callStatic()` (`PC::tag($var)`) is [`Helper::call`].
//!
//! Upstream: php-console/php-console src/PhpConsole/Helper.php

use std::cell::RefCell;

use php2rs_compatibility_tools::value::{Thrown, Value};

use crate::connector::{Connector, SharedConnector, exception};
use crate::dispatcher::IgnoreTraceCalls;
use crate::handler::Handler;
use crate::php::text;

thread_local! {
    /// `Helper::$connector` and `Helper::$isActive`, for the request of the
    /// thread.
    static REGISTERED: RefCell<Option<(SharedConnector, bool)>> = const { RefCell::new(None) };
    /// `Helper::$handler`.
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
}

/// `Helper`: short static debug calls, like `PC::debug($var, 'ta.g.s')`, on a
/// registered connector.
#[derive(Debug)]
pub struct Helper;

impl Helper {
    /// `register($connector, $handler)`: the given connector, or
    /// `Connector::getInstance()`.
    pub fn register(
        connector: Option<SharedConnector>,
        handler: Option<Handler>,
    ) -> Result<SharedConnector, Thrown> {
        if Self::is_registered() {
            return Err(exception("Helper already registered"));
        }
        drop(HANDLER.replace(handler));
        let connector = match connector {
            Some(connector) => connector,
            None => Connector::get_instance()?,
        };
        REGISTERED.set(Some((connector.clone(), connector.is_active_client())));
        Ok(connector)
    }

    /// Forgets the registered connector, as a new PHP process starts
    /// without one.
    pub fn unregister() {
        REGISTERED.set(None);
        drop(HANDLER.replace(None));
    }

    /// `isRegistered()`.
    pub fn is_registered() -> bool {
        REGISTERED.with_borrow(Option::is_some)
    }

    /// `getConnector()`.
    pub fn get_connector() -> Result<SharedConnector, Thrown> {
        REGISTERED
            .with_borrow(|registered| registered.as_ref().map(|(connector, _)| connector.clone()))
            .ok_or_else(|| {
                exception("Helper is not registered. Call PhpConsole\\Helper::register()")
            })
    }

    /// `getHandler()`: the registered handler, else
    /// `Handler::getInstance()`.
    pub fn get_handler() -> Result<Handler, Thrown> {
        Self::get_connector()?;
        if let Some(handler) = HANDLER.with_borrow(Clone::clone) {
            return Ok(handler);
        }
        let handler = Handler::get_instance()?;
        drop(HANDLER.replace(Some(handler.clone())));
        Ok(handler)
    }

    /// `debug($data, $tags, $ignoreTraceCalls)`.
    pub fn debug(data: &Value, tags: &Value, ignore_trace_calls: &IgnoreTraceCalls) {
        let registered = REGISTERED.with_borrow(Clone::clone);
        if let Some((connector, true)) = registered {
            let ignore = match ignore_trace_calls {
                IgnoreTraceCalls::Number(number) => IgnoreTraceCalls::Number(number + 1),
                other => other.clone(),
            };
            connector
                .get_debug_dispatcher()
                .dispatch_debug(data, tags, &ignore);
        }
    }

    /// `__callStatic($tags, $args)`: `PC::tags($data, $moreTags)`.
    pub fn call(tags: &str, args: &[Value]) {
        let mut tags = tags.to_owned();
        if let Some(more) = args.get(1).filter(|more| !matches!(more, Value::Null)) {
            tags.push('.');
            tags.push_str(&text(more).to_string_lossy());
        }
        Self::debug(
            args.first().unwrap_or(&Value::Null),
            &Value::from(tags),
            &IgnoreTraceCalls::Number(1),
        );
    }
}
