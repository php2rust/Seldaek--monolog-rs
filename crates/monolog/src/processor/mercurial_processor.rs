//! `MercurialProcessor`: adds the Mercurial branch and revision of the
//! working directory to `extra.hg`.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/MercurialProcessor.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, string};

use super::ProcessorInterface;
use super::git_processor::shell_exec;
use crate::{Level, LevelSpec, LogRecord};

/// `self::$cache`: the Mercurial information, read once per process.
static CACHE: OnceLock<PhpArray> = OnceLock::new();

/// `new MercurialProcessor($level)`: adds the Mercurial branch and revision of
/// the working directory to `extra.hg`.
#[derive(Debug, Clone, Copy)]
pub struct MercurialProcessor {
    level: Level,
}

impl MercurialProcessor {
    /// `new MercurialProcessor($level)`; `Psr\Log\InvalidArgumentException`
    /// for an unknown level.
    pub fn new(level: impl Into<LevelSpec>) -> Result<Self, Thrown> {
        Ok(Self {
            level: level.into().to_level()?,
        })
    }
}

impl Default for MercurialProcessor {
    fn default() -> Self {
        Self {
            level: Level::Debug,
        }
    }
}

impl ProcessorInterface for MercurialProcessor {
    fn process(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        if record.level.is_lower_than(self.level) {
            return Ok(record);
        }
        let info = CACHE.get_or_init(mercurial_info).clone();
        record.extra.insert("hg", Value::Array(info));
        Ok(record)
    }
}

/// `getMercurialInfo()`: from `hg id -nb`, which prints the revision
/// number, then the branch (and tags).
fn mercurial_info() -> PhpArray {
    let output = shell_exec(&["hg", "id", "-nb"]).unwrap_or_default();
    let output = string::trim(&output);
    let result: Vec<&[u8]> = output.split(|&byte| byte == b' ').collect();
    let mut info = PhpArray::new();
    match result.as_slice() {
        [_, branch, revision, ..] | [revision, branch] => {
            info.insert("branch", Value::string(*branch));
            info.insert("revision", Value::string(*revision));
        }
        _ => {}
    }
    info
}
