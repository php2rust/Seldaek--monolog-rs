//! `PhpConsole\Storage\ExpiringKeyValue`: a storage of keys that expire
//! by themselves, as in Memcache.
//!
//! Upstream: php-console/php-console src/PhpConsole/Storage/ExpiringKeyValue.php

use php2rs_compatibility_tools::value::string::truthy;
use php2rs_compatibility_tools::value::{PhpString, Thrown};

/// `ExpiringKeyValue`: a storage implements `set()`, `get()` and
/// `delete()`, and the provided `pop()` and `push()` work on them.
pub trait ExpiringKeyValue {
    /// `set($key, $data, $expire)`.
    fn set(&self, key: &str, data: &[u8], expire: i64) -> Result<(), Thrown>;

    /// `get($key)`.
    fn get(&self, key: &str) -> Result<Option<PhpString>, Thrown>;

    /// `delete($key)`.
    fn delete(&self, key: &str) -> Result<(), Thrown>;

    /// `$keyLifetime`.
    fn key_lifetime(&self) -> i64;

    /// `pop($key)`.
    fn pop_key(&self, key: &str) -> Result<Option<PhpString>, Thrown> {
        let data = self.get(key)?;
        if data.as_ref().is_some_and(|data| truthy(data.as_bytes())) {
            self.delete(key)?;
        }
        Ok(data)
    }

    /// `push($key, $data)`.
    fn push_key(&self, key: &str, data: &[u8]) -> Result<(), Thrown> {
        self.set(key, data, self.key_lifetime())
    }
}
