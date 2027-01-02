//! `GitProcessor`: adds the git branch and commit of the working
//! directory to `extra.git`.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/GitProcessor.php

use std::process::{Command, Stdio};
use std::sync::OnceLock;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::ProcessorInterface;
use crate::{Level, LevelSpec, LogRecord};

/// `self::$cache`: the git information, read once per process.
static CACHE: OnceLock<PhpArray> = OnceLock::new();

/// `new GitProcessor($level)`: adds the git branch and commit of the working
/// directory to `extra.git`.
#[derive(Debug, Clone, Copy)]
pub struct GitProcessor {
    level: Level,
}

impl GitProcessor {
    /// `new GitProcessor($level)`; `Psr\Log\InvalidArgumentException` for
    /// an unknown level.
    pub fn new(level: impl Into<LevelSpec>) -> Result<Self, Thrown> {
        Ok(Self {
            level: level.into().to_level()?,
        })
    }
}

impl Default for GitProcessor {
    fn default() -> Self {
        Self {
            level: Level::Debug,
        }
    }
}

impl ProcessorInterface for GitProcessor {
    fn process(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        if record.level.is_lower_than(self.level) {
            return Ok(record);
        }
        let info = CACHE.get_or_init(git_info).clone();
        record.extra.insert("git", Value::Array(info));
        Ok(record)
    }
}

/// `getGitInfo()`: the branch and commit that `git branch -v
/// --no-abbrev` marks as current, or an empty array.
fn git_info() -> PhpArray {
    let mut info = PhpArray::new();
    let Some(branches) = shell_exec(&["git", "branch", "-v", "--no-abbrev"]) else {
        return info;
    };
    let Ok(pattern) = Pcre::new(br"{^\* (.+?)\s+([a-f0-9]{40})(?:\s|$)}m") else {
        return info;
    };
    let Ok(Some(groups)) = pattern.captures_from(&branches, 0) else {
        return info;
    };
    let group = |index: usize| {
        groups
            .get(index)
            .copied()
            .flatten()
            .map_or(Value::Null, |(start, end)| {
                Value::string(&branches[start..end])
            })
    };
    info.insert("branch", group(1));
    info.insert("commit", group(2));
    info
}

/// `shell_exec($command)`: the command's standard output, or `None` when
/// it cannot run or prints nothing. Its standard error is not captured,
/// as in PHP.
pub(super) fn shell_exec(command: &[&str]) -> Option<Vec<u8>> {
    let (program, arguments) = command.split_first()?;
    let output = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .ok()?;
    (!output.stdout.is_empty()).then_some(output.stdout)
}
