//! `PhpConsole\Storage\Session`: keeps postponed responses in
//! `$_SESSION`, which the [`Environment`](crate::Environment) gives.
//!
//! PHP starts the session when it is not active and registers
//! `session_write_close()` for the end of the request; the environment's
//! session does both.
//!
//! Upstream: php-console/php-console src/PhpConsole/Storage/Session.php

use std::sync::atomic::{AtomicI64, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};

use super::{AllKeysList, Storage};
use crate::connector::{SharedEnvironment, lock};

/// `Session`: keeps postponed responses in `$_SESSION`, which the
/// [`Environment`](crate::Environment) gives.
#[derive(Debug)]
pub struct Session {
    key: String,
    environment: SharedEnvironment,
    key_lifetime: AtomicI64,
}

impl Session {
    /// `new Session($sessionKey)`; PHP's default key is
    /// `__PHP_Console_postponed`.
    pub fn new(session_key: &str, environment: SharedEnvironment) -> Self {
        Self {
            key: session_key.to_owned(),
            environment,
            key_lifetime: AtomicI64::new(60),
        }
    }
}

impl AllKeysList for Session {
    fn get_keys_data(&self) -> Result<PhpArray, Thrown> {
        let session = lock(self.environment.session());
        Ok(match session.get(&Key::from(self.key.as_str())) {
            Some(Value::Array(keys_data)) => keys_data.clone(),
            _ => PhpArray::new(),
        })
    }

    fn save_keys_data(&self, keys_data: PhpArray) -> Result<(), Thrown> {
        lock(self.environment.session()).insert(self.key.as_str(), Value::Array(keys_data));
        Ok(())
    }

    fn key_lifetime(&self) -> i64 {
        self.key_lifetime.load(Ordering::Relaxed)
    }
}

impl Storage for Session {
    fn pop(&self, key: &str) -> Result<Option<PhpString>, Thrown> {
        self.pop_key(key)
    }

    fn push(&self, key: &str, data: &[u8]) -> Result<(), Thrown> {
        self.push_key(key, data)
    }

    fn set_key_lifetime(&self, seconds: i64) {
        self.key_lifetime.store(seconds, Ordering::Relaxed);
    }
}
