//! `OverflowHandler`: holds back the records of a level until there are
//! more than a threshold of them, then passes them all on, and every
//! later one at once.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/OverflowHandler.php

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::Thrown;

use super::{AbstractHandler, FormattableHandlerInterface, HandlerInterface, nested};
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, SharedHandler};

/// The thresholds left and the records held back, by level value.
#[derive(Debug, Default)]
struct State {
    threshold_map: HashMap<i64, i64>,
    buffer: HashMap<i64, Vec<LogRecord>>,
}

/// `new OverflowHandler($handler, $thresholdMap, $level, $bubble)`: holds back
/// the records of a level until there are more than a threshold of them, then
/// passes them all on, and every later one at once.
pub struct OverflowHandler {
    base: AbstractHandler,
    handler: SharedHandler,
    initial_threshold_map: HashMap<i64, i64>,
    state: Mutex<State>,
}

impl fmt::Debug for OverflowHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OverflowHandler")
            .field("base", &self.base)
            .field("handler", &self.handler.class())
            .finish_non_exhaustive()
    }
}

impl OverflowHandler {
    /// `new OverflowHandler($handler, $thresholdMap, $level, $bubble)`:
    /// `threshold_map` gives, by level value, how many records of the
    /// level are held back. `Psr\Log\InvalidArgumentException` for an
    /// unknown level.
    pub fn new(
        handler: SharedHandler,
        threshold_map: impl IntoIterator<Item = (i64, i64)>,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        let threshold_map: HashMap<i64, i64> = threshold_map.into_iter().collect();
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            handler,
            initial_threshold_map: threshold_map.clone(),
            state: Mutex::new(State {
                threshold_map,
                buffer: HashMap::new(),
            }),
        })
    }

    /// The base handler: level and bubble.
    pub const fn base(&self) -> &AbstractHandler {
        &self.base
    }
}

impl HandlerInterface for OverflowHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.base.is_handling(record)
    }

    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        if record.level.is_lower_than(self.base.get_level()) {
            return Ok(false);
        }
        let level = record.level.value();
        let held = {
            let mut state = lock(&self.state);
            let threshold = state.threshold_map.entry(level).or_insert(0);
            if *threshold > 0 {
                *threshold -= 1;
                state.buffer.entry(level).or_default().push(record);
                return Ok(!self.base.get_bubble());
            }
            if *threshold == 0 {
                *threshold -= 1;
                state.buffer.remove(&level).unwrap_or_default()
            } else {
                Vec::new()
            }
        };
        for buffered in held {
            self.handler.handle(buffered)?;
        }
        self.handler.handle(record)?;
        Ok(!self.base.get_bubble())
    }

    /// `reset()`: drops the records held back and starts the thresholds
    /// again.
    fn reset(&self) {
        *lock(&self.state) = State {
            threshold_map: self.initial_threshold_map.clone(),
            buffer: HashMap::new(),
        };
        self.handler.reset();
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        Some(self)
    }
}

impl FormattableHandlerInterface for OverflowHandler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        nested::set_formatter(&*self.handler, formatter)
    }

    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        nested::get_formatter(&*self.handler)
    }
}

/// `Level::Debug`, the default level.
impl From<SharedHandler> for OverflowHandler {
    fn from(handler: SharedHandler) -> Self {
        Self {
            base: AbstractHandler::with_level(Level::Debug, true),
            handler,
            initial_threshold_map: HashMap::new(),
            state: Mutex::new(State::default()),
        }
    }
}
