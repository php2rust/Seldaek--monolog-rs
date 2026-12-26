//! `PhpConsole\Storage\AllKeysList`: a storage that reads and writes all
//! its keys at once.
//!
//! Upstream: php-console/php-console src/PhpConsole/Storage/AllKeysList.php

use php2rs_compatibility_tools::value::ops::less;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};

use super::time;

/// `AllKeysList`: a storage implements the two abstract methods, and the
/// provided `pop()` and `push()` work on them.
pub trait AllKeysList {
    /// `getKeysData()`.
    fn get_keys_data(&self) -> Result<PhpArray, Thrown>;

    /// `saveKeysData($keysData)`.
    fn save_keys_data(&self, keys_data: PhpArray) -> Result<(), Thrown>;

    /// `$keyLifetime`.
    fn key_lifetime(&self) -> i64;

    /// `pop($key)`.
    fn pop_key(&self, key: &str) -> Result<Option<PhpString>, Thrown> {
        let mut keys_data = self.get_keys_data()?;
        let key = Key::from(key);
        let key_data = match keys_data.get(&key) {
            None | Some(Value::Null) => return Ok(None),
            Some(Value::Array(item)) => match item.get(&Key::from("data")) {
                Some(Value::String(data)) => Some(data.clone()),
                _ => None,
            },
            Some(_) => None,
        };
        keys_data.remove(&key);
        self.save_keys_data(keys_data)?;
        Ok(key_data)
    }

    /// `push($key, $data)`.
    fn push_key(&self, key: &str, data: &[u8]) -> Result<(), Thrown> {
        let mut keys_data = self.get_keys_data()?;
        clear_expired_keys(&mut keys_data, self.key_lifetime());
        let mut item = PhpArray::new();
        item.insert("time", Value::Int(time()));
        item.insert("data", Value::String(data.into()));
        keys_data.insert(key, Value::Array(item));
        self.save_keys_data(keys_data)
    }
}

/// `clearExpiredKeys($keysData)`.
fn clear_expired_keys(keys_data: &mut PhpArray, key_lifetime: i64) {
    let expire_time = time() - key_lifetime;
    let expired: Vec<Key> = keys_data
        .iter()
        .filter(|(_, item)| match item {
            Value::Array(item) => item
                .get(&Key::from("time"))
                .is_some_and(|time| less(time, &Value::Int(expire_time))),
            _ => false,
        })
        .map(|(key, _)| key.clone())
        .collect();
    for key in expired {
        keys_data.remove(&key);
    }
}
