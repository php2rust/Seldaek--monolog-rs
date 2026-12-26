//! `AbstractHandler`'s level and bubbling, with the state of
//! `ProcessableHandlerTrait` and `FormattableHandlerTrait`. Handlers
//! keep one [`AbstractHandler`] and give it their calls.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/AbstractHandler.php src/Monolog/Handler/ProcessableHandlerTrait.php src/Monolog/Handler/FormattableHandlerTrait.php

use std::fmt;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::Thrown;

use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, SharedProcessor};

/// The state every handler of the `AbstractHandler` family has: its
/// minimum level, whether records bubble on, its processors and its
/// formatter.
pub struct AbstractHandler {
    state: Mutex<State>,
}

struct State {
    level: Level,
    bubble: bool,
    processors: Vec<SharedProcessor>,
    formatter: Option<SharedFormatter>,
}

impl fmt::Debug for AbstractHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = lock(&self.state);
        f.debug_struct("AbstractHandler")
            .field("level", &state.level)
            .field("bubble", &state.bubble)
            .field("processors", &state.processors.len())
            .finish_non_exhaustive()
    }
}

impl Default for AbstractHandler {
    fn default() -> Self {
        Self::with_level(Level::Debug, true)
    }
}

impl AbstractHandler {
    /// `__construct($level, $bubble)`: an unknown level is
    /// `Psr\Log\InvalidArgumentException`.
    pub fn new(level: impl Into<LevelSpec>, bubble: bool) -> Result<Self, Thrown> {
        Ok(Self::with_level(level.into().to_level()?, bubble))
    }

    /// `__construct($level, $bubble)` with a [`Level`].
    pub const fn with_level(level: Level, bubble: bool) -> Self {
        Self {
            state: Mutex::new(State {
                level,
                bubble,
                processors: Vec::new(),
                formatter: None,
            }),
        }
    }

    /// `isHandling($record)`: the record's level is at least the
    /// handler's.
    pub fn is_handling(&self, record: &LogRecord) -> bool {
        record.level.value() >= lock(&self.state).level.value()
    }

    /// `setLevel($level)`.
    pub fn set_level(&self, level: impl Into<LevelSpec>) -> Result<&Self, Thrown> {
        let level = level.into().to_level()?;
        lock(&self.state).level = level;
        Ok(self)
    }

    /// `getLevel()`.
    pub fn get_level(&self) -> Level {
        lock(&self.state).level
    }

    /// `setBubble($bubble)`: whether records go on to the next handler
    /// after this one.
    pub fn set_bubble(&self, bubble: bool) -> &Self {
        lock(&self.state).bubble = bubble;
        self
    }

    /// `getBubble()`.
    pub fn get_bubble(&self) -> bool {
        lock(&self.state).bubble
    }

    /// `pushProcessor($callback)`.
    pub fn push_processor(&self, processor: SharedProcessor) {
        lock(&self.state).processors.insert(0, processor);
    }

    /// `popProcessor()`.
    pub fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        let mut state = lock(&self.state);
        if state.processors.is_empty() {
            return Err(Thrown::new(
                "LogicException",
                "You tried to pop from an empty processor stack.",
                0,
            ));
        }
        Ok(state.processors.remove(0))
    }

    /// Whether any processor is set.
    pub fn has_processors(&self) -> bool {
        !lock(&self.state).processors.is_empty()
    }

    /// `processRecord($record)`: the record through each processor.
    pub fn process_record(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        let processors = lock(&self.state).processors.clone();
        for processor in processors {
            record = processor.process(record)?;
        }
        Ok(record)
    }

    /// `resetProcessors()`: resets each processor that is resettable.
    pub fn reset_processors(&self) {
        let processors = lock(&self.state).processors.clone();
        for processor in processors {
            processor.reset();
        }
    }

    /// `setFormatter($formatter)`.
    pub fn set_formatter(&self, formatter: SharedFormatter) {
        lock(&self.state).formatter = Some(formatter);
    }

    /// `getFormatter()`: the formatter; the first call without one sets
    /// `default()`.
    pub fn get_formatter(
        &self,
        default: impl FnOnce() -> Result<SharedFormatter, Thrown>,
    ) -> Result<SharedFormatter, Thrown> {
        let mut state = lock(&self.state);
        if let Some(formatter) = &state.formatter {
            return Ok(formatter.clone());
        }
        let formatter = default()?;
        state.formatter = Some(formatter.clone());
        drop(state);
        Ok(formatter)
    }
}
