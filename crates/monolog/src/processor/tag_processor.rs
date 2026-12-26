//! `TagProcessor`: adds a list of tags to `extra.tags`.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/TagProcessor.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::ProcessorInterface;
use crate::shared::lock;
use crate::{LogRecord, utils};

/// `new TagProcessor($tags)`. The tags can change after the processor is
/// shared, as PHP's `setTags()` and `addTags()` change the one instance.
#[derive(Debug, Default)]
pub struct TagProcessor {
    tags: Mutex<PhpArray>,
}

impl TagProcessor {
    /// `new TagProcessor($tags)`.
    pub const fn new(tags: PhpArray) -> Self {
        Self {
            tags: Mutex::new(tags),
        }
    }

    /// `addTags($tags)`: `array_merge()` with the tags already set.
    pub fn add_tags(&self, tags: &PhpArray) -> &Self {
        let mut current = lock(&self.tags);
        *current = utils::array_merge(&current, tags);
        drop(current);
        self
    }

    /// `setTags($tags)`.
    pub fn set_tags(&self, tags: PhpArray) -> &Self {
        *lock(&self.tags) = tags;
        self
    }
}

impl ProcessorInterface for TagProcessor {
    fn process(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        let tags = lock(&self.tags).clone();
        record.extra.insert("tags", Value::Array(tags));
        Ok(record)
    }
}
