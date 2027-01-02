//! `FingersCrossedHandler`: keeps the records until one activates the
//! handler (by default a warning or worse), then passes them all on.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/FingersCrossedHandler.php

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::{fmt, mem};

use php2rs_compatibility_tools::value::Thrown;

use super::fingers_crossed::{ActivationStrategyInterface, ErrorLevelActivationStrategy};
use super::nested::{self, Nested, NestedHandler};
use super::{
    AbstractHandler, FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
};
use crate::shared::{lock, shared};
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, SharedHandler, SharedProcessor};

/// A shared activation strategy.
#[expect(
    clippy::disallowed_types,
    reason = "a PHP object is a handle: the strategy may be shared"
)]
pub type SharedActivationStrategy = Arc<dyn ActivationStrategyInterface>;

/// `$activationStrategy`: a strategy, or a level for an
/// [`ErrorLevelActivationStrategy`].
#[derive(Clone)]
pub enum Activation {
    /// An action level.
    Level(LevelSpec),
    /// A strategy.
    Strategy(SharedActivationStrategy),
}

impl Default for Activation {
    /// `null`: a warning or worse.
    fn default() -> Self {
        Self::Level(Level::Warning.into())
    }
}

impl<T: Into<LevelSpec>> From<T> for Activation {
    fn from(level: T) -> Self {
        Self::Level(level.into())
    }
}

/// `new FingersCrossedHandler(...)`'s options after the handler.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the boolean arguments of FingersCrossedHandler's constructor"
)]
pub struct FingersCrossedOptions {
    /// `$activationStrategy`.
    pub activation: Activation,
    /// `$bufferSize`: the most records kept; 0 for no limit.
    pub buffer_size: usize,
    /// `$bubble`.
    pub bubble: bool,
    /// `$stopBuffering`: after it is activated, the handler passes each
    /// record on at once, until it is reset.
    pub stop_buffering: bool,
    /// `$passthruLevel`: at close or reset, the buffered records of this
    /// level or worse are passed on even without activation.
    pub passthru_level: Option<LevelSpec>,
}

impl Default for FingersCrossedOptions {
    fn default() -> Self {
        Self {
            activation: Activation::default(),
            buffer_size: 0,
            bubble: true,
            stop_buffering: true,
            passthru_level: None,
        }
    }
}

/// The buffer and whether records are buffered.
#[derive(Debug, Default)]
struct State {
    buffering: bool,
    buffer: VecDeque<LogRecord>,
}

/// `new FingersCrossedHandler($handler, $activationStrategy, $bufferSize,
/// $bubble, $stopBuffering, $passthruLevel)`: keeps the records until one
/// activates the handler, then passes them all on.
///
/// By default, a warning or worse activates it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the boolean arguments of FingersCrossedHandler's constructor"
)]
pub struct FingersCrossedHandler {
    handler: NestedHandler,
    activation_strategy: SharedActivationStrategy,
    buffer_size: usize,
    bubble: bool,
    stop_buffering: bool,
    passthru_level: Option<Level>,
    state: Mutex<State>,
    /// The processors (`ProcessableHandlerTrait`).
    base: AbstractHandler,
}

impl fmt::Debug for FingersCrossedHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FingersCrossedHandler")
            .field("handler", &self.handler)
            .field("buffer_size", &self.buffer_size)
            .field("bubble", &self.bubble)
            .field("stop_buffering", &self.stop_buffering)
            .field("passthru_level", &self.passthru_level)
            .finish_non_exhaustive()
    }
}

impl FingersCrossedHandler {
    /// `new FingersCrossedHandler($handler)` with the default options.
    pub fn new(handler: impl Into<Nested>) -> Self {
        Self::build(
            handler.into(),
            shared(ErrorLevelActivationStrategy::from(Level::Warning)),
            &FingersCrossedOptions::default(),
            None,
        )
    }

    /// `new FingersCrossedHandler($handler, ...)`;
    /// `Psr\Log\InvalidArgumentException` for an unknown level.
    pub fn with_options(
        handler: impl Into<Nested>,
        options: &FingersCrossedOptions,
    ) -> Result<Self, Thrown> {
        let strategy: SharedActivationStrategy = match &options.activation {
            Activation::Strategy(strategy) => strategy.clone(),
            Activation::Level(level) => shared(ErrorLevelActivationStrategy::new(level.clone())?),
        };
        let passthru_level = options
            .passthru_level
            .clone()
            .map(|level| level.to_level())
            .transpose()?;
        Ok(Self::build(
            handler.into(),
            strategy,
            options,
            passthru_level,
        ))
    }

    fn build(
        handler: Nested,
        activation_strategy: SharedActivationStrategy,
        options: &FingersCrossedOptions,
        passthru_level: Option<Level>,
    ) -> Self {
        Self {
            handler: NestedHandler::new(handler),
            activation_strategy,
            buffer_size: options.buffer_size,
            bubble: options.bubble,
            stop_buffering: options.stop_buffering,
            passthru_level,
            state: Mutex::new(State {
                buffering: true,
                buffer: VecDeque::new(),
            }),
            base: AbstractHandler::default(),
        }
    }

    /// `activate()`: the buffered records go to the nested handler.
    pub fn activate(&self) -> Result<(), Thrown> {
        let records: Vec<LogRecord> = {
            let mut state = lock(&self.state);
            if self.stop_buffering {
                state.buffering = false;
            }
            state.buffer.drain(..).collect()
        };
        self.get_handler(records.last())?.handle_batch(records)
    }

    /// The protected `$buffer`, which PHP's tests read through
    /// reflection: the records kept until activation.
    pub fn buffered_records(&self) -> Vec<LogRecord> {
        lock(&self.state).buffer.iter().cloned().collect()
    }

    /// `clear()`: the buffer is dropped, then the handler is reset.
    pub fn clear(&self) -> Result<(), Thrown> {
        lock(&self.state).buffer.clear();
        self.try_reset()
    }

    /// `reset()`, with the errors PHP lets go to the caller.
    pub fn try_reset(&self) -> Result<(), Thrown> {
        self.flush_buffer()?;
        self.base.reset_processors();
        self.get_handler(None)?.reset();
        Ok(())
    }

    /// `flushBuffer()`: the records of the passthru level or worse go to
    /// the nested handler; the rest are dropped.
    fn flush_buffer(&self) -> Result<(), Thrown> {
        let buffer = {
            let mut state = lock(&self.state);
            state.buffering = true;
            mem::take(&mut state.buffer)
        };
        let records: Vec<LogRecord> = self.passthru_level.map_or_else(Vec::new, |level| {
            buffer
                .into_iter()
                .filter(|record| level.includes(record.level))
                .collect()
        });
        if records.is_empty() {
            return Ok(());
        }
        self.get_handler(records.last())?.handle_batch(records)
    }

    /// `getHandler($record)`: the nested handler, made by its closure on
    /// first use.
    pub fn get_handler(&self, record: Option<&LogRecord>) -> Result<SharedHandler, Thrown> {
        self.handler.get(record)
    }
}

impl HandlerInterface for FingersCrossedHandler {
    fn is_handling(&self, _: &LogRecord) -> bool {
        true
    }

    fn handle(&self, mut record: LogRecord) -> Result<bool, Thrown> {
        if self.base.has_processors() {
            record = self.base.process_record(record)?;
        }
        let mut state = lock(&self.state);
        if state.buffering {
            let activated = self.activation_strategy.is_handler_activated(&record);
            state.buffer.push_back(record);
            if self.buffer_size > 0 && state.buffer.len() > self.buffer_size {
                state.buffer.pop_front();
            }
            drop(state);
            if activated {
                self.activate()?;
            }
        } else {
            drop(state);
            self.get_handler(Some(&record))?.handle(record)?;
        }
        Ok(!self.bubble)
    }

    fn close(&self) -> Result<(), Thrown> {
        self.flush_buffer()?;
        self.get_handler(None)?.close()
    }

    fn reset(&self) {
        // PHP lets these errors go to the caller; reset() returns nothing
        // here. `try_reset()` returns them.
        let _ = self.try_reset();
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        Some(self)
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        Some(self)
    }
}

impl ProcessableHandlerInterface for FingersCrossedHandler {
    fn push_processor(&self, processor: SharedProcessor) {
        self.base.push_processor(processor);
    }

    fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        self.base.pop_processor()
    }
}

impl FormattableHandlerInterface for FingersCrossedHandler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        nested::set_formatter(&*self.get_handler(None)?, formatter)
    }

    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        nested::get_formatter(&*self.get_handler(None)?)
    }
}
