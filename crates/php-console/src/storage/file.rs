//! `PhpConsole\Storage\File`: keeps postponed responses in a file, as one
//! JSON line, under an exclusive lock.
//!
//! Upstream: php-console/php-console src/PhpConsole/Storage/File.php

use std::fs::{self, OpenOptions, TryLockError};
use std::io::{BufRead as _, BufReader, Seek as _, SeekFrom, Write as _};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::json::{self, JSON_UNESCAPED_UNICODE};
use php2rs_compatibility_tools::value::string::truthy;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

use super::{AllKeysList, Storage};
use crate::connector::{exception, lock};
use crate::environment::Environment;

/// `File`: keeps postponed responses in a file, as one JSON line, under an
/// exclusive lock.
#[derive(Debug)]
pub struct File {
    path: String,
    handle: Mutex<Option<fs::File>>,
    key_lifetime: AtomicI64,
}

impl File {
    /// `new File($filePath, $validatePathNotUnderDocRoot)`: the file is
    /// made when it does not exist; with the check, a file under the
    /// request's `DOCUMENT_ROOT` is refused.
    pub fn new(
        file_path: &str,
        validate_path_not_under_doc_root: bool,
        environment: &dyn Environment,
    ) -> Result<Self, Thrown> {
        if fs::metadata(file_path).is_err() && fs::write(file_path, b"").is_err() {
            return Err(exception(format!("Unable to write file {file_path}")));
        }
        let path = fs::canonicalize(file_path).map_or_else(
            |_| String::new(),
            |path| path.to_string_lossy().into_owned(),
        );
        let storage = Self {
            path,
            handle: Mutex::new(None),
            key_lifetime: AtomicI64::new(60),
        };
        if validate_path_not_under_doc_root && storage.is_path_under_doc_root(environment) {
            return Err(exception(format!(
                "Path {} is under DOCUMENT_ROOT. It's insecure!",
                storage.path
            )));
        }
        Ok(storage)
    }

    /// `isPathUnderDocRoot()`.
    fn is_path_under_doc_root(&self, environment: &dyn Environment) -> bool {
        environment.server("DOCUMENT_ROOT").is_some_and(|doc_root| {
            truthy(doc_root.as_bytes()) && self.path.as_bytes().starts_with(doc_root.as_bytes())
        })
    }

    /// `initFileHandler()`: opens the file and waits for its lock.
    fn init_file_handler(&self) -> Result<(), Thrown> {
        let file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(&self.path)
            .map_err(|_| exception(format!("Unable to read/write file {}", self.path)))?;
        loop {
            match file.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(10)),
                Err(TryLockError::Error(_)) => {
                    return Err(exception(format!(
                        "Unable to read/write file {}",
                        self.path
                    )));
                }
            }
        }
        *lock(&self.handle) = Some(file);
        Ok(())
    }

    /// `closeFileHandler()`.
    fn close_file_handler(&self) {
        let file = lock(&self.handle).take();
        if let Some(file) = file {
            let _ = file.unlock();
        }
    }
}

impl AllKeysList for File {
    /// `getKeysData()`: the first line, as JSON.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the file stays locked while it is read or written"
    )]
    fn get_keys_data(&self) -> Result<PhpArray, Thrown> {
        let mut handler = lock(&self.handle);
        let Some(file) = handler.as_mut() else {
            return Ok(PhpArray::new());
        };
        let _ = file.seek(SeekFrom::Start(0));
        let mut line = Vec::new();
        let _ = BufReader::new(&*file).read_until(b'\n', &mut line);
        Ok(match json::decode_assoc(&line, 512, false) {
            Ok(Value::Array(keys_data)) if !keys_data.is_empty() => keys_data,
            _ => PhpArray::new(),
        })
    }

    /// `saveKeysData($keysData)`.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the file stays locked while it is read or written"
    )]
    fn save_keys_data(&self, keys_data: PhpArray) -> Result<(), Thrown> {
        let mut handler = lock(&self.handle);
        let Some(file) = handler.as_mut() else {
            return Ok(());
        };
        let encoded = json::encode(&Value::Array(keys_data), JSON_UNESCAPED_UNICODE, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();
        let _ = file.set_len(0);
        let _ = file.write_all(encoded.as_bytes());
        Ok(())
    }

    fn key_lifetime(&self) -> i64 {
        self.key_lifetime.load(Ordering::Relaxed)
    }
}

impl Storage for File {
    fn pop(&self, key: &str) -> Result<Option<PhpString>, Thrown> {
        self.init_file_handler()?;
        let result = self.pop_key(key);
        self.close_file_handler();
        result
    }

    fn push(&self, key: &str, data: &[u8]) -> Result<(), Thrown> {
        self.init_file_handler()?;
        let result = self.push_key(key, data);
        self.close_file_handler();
        result
    }

    fn set_key_lifetime(&self, seconds: i64) {
        self.key_lifetime.store(seconds, Ordering::Relaxed);
    }
}

impl Drop for File {
    /// `__destruct()`.
    fn drop(&mut self) {
        self.close_file_handler();
    }
}
