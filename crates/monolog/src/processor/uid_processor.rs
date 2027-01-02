//! `UidProcessor`: adds a random id to `extra.uid`, the same for every
//! record until the processor is reset.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/UidProcessor.php

use std::fmt::Write as _;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::{Thrown, Value};

use super::ProcessorInterface;
use crate::LogRecord;
use crate::resettable_interface::ResettableInterface;
use crate::shared::lock;

/// `new UidProcessor($length)`: adds a random id to `extra.uid`, the same for
/// every record until the processor is reset.
#[derive(Debug)]
pub struct UidProcessor {
    uid: Mutex<String>,
}

impl UidProcessor {
    /// `new UidProcessor($length)`: `InvalidArgumentException` when the
    /// length is not 1 to 32; what `random_bytes()` throws when the
    /// system has no random source.
    pub fn new(length: i64) -> Result<Self, Thrown> {
        let length = usize::try_from(length)
            .ok()
            .filter(|length| (1..=32).contains(length))
            .ok_or_else(|| {
                Thrown::new(
                    "InvalidArgumentException",
                    "The uid length must be an integer between 1 and 32",
                    0,
                )
            })?;
        Ok(Self {
            uid: Mutex::new(generate_uid(length)?),
        })
    }

    /// `getUid()`.
    pub fn get_uid(&self) -> String {
        lock(&self.uid).clone()
    }
}

impl ProcessorInterface for UidProcessor {
    fn process(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        record.extra.insert("uid", Value::from(self.get_uid()));
        Ok(record)
    }

    fn reset(&self) {
        ResettableInterface::reset(self);
    }
}

impl ResettableInterface for UidProcessor {
    /// `reset()`: a new id of the same length. The old id stays when the
    /// system has no random source; PHP would throw.
    fn reset(&self) {
        let mut uid = lock(&self.uid);
        if let Ok(new) = generate_uid(uid.len()) {
            *uid = new;
        }
    }
}

/// `generateUid($length)`: `$length` hex digits of
/// `random_bytes(ceil($length / 2))`.
fn generate_uid(length: usize) -> Result<String, Thrown> {
    let mut bytes = vec![0; length.div_ceil(2)];
    getrandom::fill(&mut bytes)
        .map_err(|e| Thrown::new("Random\\RandomException", e.to_string(), 0))?;
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(hex, "{byte:02x}");
    }
    hex.truncate(length);
    Ok(hex)
}
