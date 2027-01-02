//! `PhpConsole\Storage`: where postponed responses wait for the client.
//!
//! Upstream: php-console/php-console src/PhpConsole/Storage.php

mod all_keys_list;
mod expiring_key_value;
mod file;
mod session;

use std::fmt;
#[expect(
    clippy::disallowed_types,
    reason = "a storage is shared by the connector and the caller, as PHP shares the object"
)]
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::{PhpString, Thrown};

pub use self::all_keys_list::AllKeysList;
pub use self::expiring_key_value::ExpiringKeyValue;
pub use self::file::File;
pub use self::session::Session;

/// A storage, shared as PHP shares the object.
#[expect(clippy::disallowed_types, reason = "see the import")]
pub type SharedStorage = Arc<dyn Storage>;

/// `Storage`: where postponed responses wait for the client.
pub trait Storage: Send + Sync {
    /// `pop($key)`: the data of `key`, which is then removed.
    fn pop(&self, key: &str) -> Result<Option<PhpString>, Thrown>;

    /// `push($key, $data)`.
    fn push(&self, key: &str, data: &[u8]) -> Result<(), Thrown>;

    /// `setKeyLifetime($seconds)`: how long a key is kept; 60 seconds by
    /// default.
    fn set_key_lifetime(&self, seconds: i64);
}

impl fmt::Debug for dyn Storage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Storage")
    }
}

/// `time()`.
pub fn time() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}
