//! `PhpConsole\Helper` (and its alias `PC`): short static debug calls,
//! like `PC::debug($var, 'ta.g.s')`, on a registered connector.
//!
//! PHP's `__callStatic()` (`PC::tag($var)`) is [`Helper::call`]. The
//! error handler that PHP's `getHandler()` gives is not ported.
//!
//! Upstream: php-console/php-console src/PhpConsole/Helper.php

use std::sync::Mutex;

use php_value::{Thrown, Value};

use crate::connector::{Connector, SharedConnector, exception, lock};
use crate::dispatcher::IgnoreTraceCalls;
use crate::php::text;

/// `Helper::$connector` and `Helper::$isActive`.
static REGISTERED: Mutex<Option<(SharedConnector, bool)>> = Mutex::new(None);

/// `Helper`.
#[derive(Debug)]
pub struct Helper;

impl Helper {
    /// `register($connector)`: the given connector, or
    /// `Connector::getInstance()`.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the check and the change are one step under the lock"
    )]
    pub fn register(connector: Option<SharedConnector>) -> Result<SharedConnector, Thrown> {
        let mut registered = lock(&REGISTERED);
        if registered.is_some() {
            return Err(exception("Helper already registered"));
        }
        let connector = match connector {
            Some(connector) => connector,
            None => Connector::get_instance()?,
        };
        *registered = Some((connector.clone(), connector.is_active_client()));
        Ok(connector)
    }

    /// Forgets the registered connector, as a new PHP process starts
    /// without one.
    pub fn unregister() {
        *lock(&REGISTERED) = None;
    }

    /// `isRegistered()`.
    pub fn is_registered() -> bool {
        lock(&REGISTERED).is_some()
    }

    /// `getConnector()`.
    pub fn get_connector() -> Result<SharedConnector, Thrown> {
        lock(&REGISTERED)
            .as_ref()
            .map(|(connector, _)| connector.clone())
            .ok_or_else(|| {
                exception("Helper is not registered. Call PhpConsole\\Helper::register()")
            })
    }

    /// `debug($data, $tags, $ignoreTraceCalls)`.
    pub fn debug(data: &Value, tags: &Value, ignore_trace_calls: &IgnoreTraceCalls) {
        let registered = lock(&REGISTERED).clone();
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
