//! `BufferHandler`: keeps the records and gives them to the nested
//! handler as one batch when it is flushed or closed.
//!
//! PHP flushes the buffer at the end of the request (a shutdown
//! function). A Rust program has no such point, so the buffer is flushed
//! when the handler is dropped.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/BufferHandler.php

use std::collections::VecDeque;
use std::fmt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::Thrown;

use super::deduplication_handler::Deduplication;
use super::{
    AbstractHandler, FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
    nested,
};
use crate::shared::lock;
use crate::{Level, LevelSpec, LogRecord, SharedFormatter, SharedHandler, SharedProcessor};

/// `new BufferHandler(...)`'s options after the handler.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the boolean arguments of BufferHandler's constructor"
)]
pub struct BufferHandlerOptions {
    /// `$bufferLimit`: the most records kept; 0 for no limit.
    pub buffer_limit: usize,
    /// `$level`: the least severe level kept.
    pub level: Level,
    /// `$bubble`.
    pub bubble: bool,
    /// `$flushOnOverflow`: a full buffer is flushed, instead of losing its
    /// oldest record.
    pub flush_on_overflow: bool,
}

impl Default for BufferHandlerOptions {
    fn default() -> Self {
        Self {
            buffer_limit: 0,
            level: Level::Debug,
            bubble: true,
            flush_on_overflow: false,
        }
    }
}

/// `new BufferHandler($handler, $bufferLimit, $level, $bubble,
/// $flushOnOverflow)`: keeps the records and gives them to the nested handler
/// as one batch when it is flushed or closed.
pub struct BufferHandler {
    base: AbstractHandler,
    handler: Mutex<SharedHandler>,
    buffer_limit: usize,
    flush_on_overflow: bool,
    buffer: Mutex<VecDeque<LogRecord>>,
    /// A record came: PHP registers its shutdown function then.
    initialized: AtomicBool,
    /// `DeduplicationHandler`'s `flush()`.
    dedup: Option<Deduplication>,
}

impl fmt::Debug for BufferHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BufferHandler")
            .field("base", &self.base)
            .field("buffer_limit", &self.buffer_limit)
            .field("flush_on_overflow", &self.flush_on_overflow)
            .finish_non_exhaustive()
    }
}

impl BufferHandler {
    /// `new BufferHandler($handler)` with default options.
    pub fn new(handler: SharedHandler) -> Self {
        Self::with_options(handler, BufferHandlerOptions::default())
    }

    /// `new BufferHandler($handler, ...)`.
    pub fn with_options(handler: SharedHandler, options: BufferHandlerOptions) -> Self {
        Self {
            base: AbstractHandler::with_level(options.level, options.bubble),
            handler: Mutex::new(handler),
            buffer_limit: options.buffer_limit,
            flush_on_overflow: options.flush_on_overflow,
            buffer: Mutex::new(VecDeque::new()),
            initialized: AtomicBool::new(false),
            dedup: None,
        }
    }

    /// `new BufferHandler($handler, $bufferLimit, $level, ...)` with a
    /// level given as a name or number.
    pub fn with_level(
        handler: SharedHandler,
        buffer_limit: usize,
        level: impl Into<LevelSpec>,
    ) -> Result<Self, Thrown> {
        Ok(Self::with_options(
            handler,
            BufferHandlerOptions {
                buffer_limit,
                level: level.into().to_level()?,
                ..BufferHandlerOptions::default()
            },
        ))
    }

    /// The base handler: level and bubble.
    pub const fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn nested(&self) -> SharedHandler {
        lock(&self.handler).clone()
    }

    /// A buffer handler whose flush skips duplicates.
    pub(super) fn deduplicating(
        handler: SharedHandler,
        bubble: bool,
        dedup: Deduplication,
    ) -> Self {
        let mut buffer = Self::with_options(
            handler,
            BufferHandlerOptions {
                bubble,
                ..BufferHandlerOptions::default()
            },
        );
        buffer.dedup = Some(dedup);
        buffer
    }

    /// `DeduplicationHandler`'s part.
    pub(super) const fn deduplication(&self) -> Option<&Deduplication> {
        self.dedup.as_ref()
    }

    /// `flush()`: the buffered records go to the nested handler as one
    /// batch. The buffer is cleared after the nested handler took them.
    pub fn flush(&self) -> Result<(), Thrown> {
        let records: Vec<LogRecord> = lock(&self.buffer).iter().cloned().collect();
        if records.is_empty() {
            return Ok(());
        }
        if self.dedup.as_ref().is_some_and(Deduplication::is_skipped) {
            self.nested().handle_batch(records)?;
            self.clear();
            return Ok(());
        }
        let pass = self
            .dedup
            .as_ref()
            .is_none_or(|dedup| dedup.passthru(&records));
        if pass {
            self.nested().handle_batch(records)?;
        }
        self.clear();
        if let Some(dedup) = &self.dedup {
            dedup.collect_logs()?;
        }
        Ok(())
    }

    /// `clear()`: the buffered records are dropped.
    pub fn clear(&self) {
        lock(&self.buffer).clear();
    }

    /// The protected `$buffer`, which PHP's tests read through
    /// reflection: the records not flushed yet.
    pub fn buffered_records(&self) -> Vec<LogRecord> {
        lock(&self.buffer).iter().cloned().collect()
    }

    /// `setHandler($handler)`.
    pub fn set_handler(&self, handler: SharedHandler) {
        *lock(&self.handler) = handler;
    }
}

impl HandlerInterface for BufferHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.base.is_handling(record)
    }

    fn handle(&self, mut record: LogRecord) -> Result<bool, Thrown> {
        if record.level.is_lower_than(self.base.get_level()) {
            return Ok(false);
        }
        self.initialized.store(true, Ordering::Relaxed);
        if self.buffer_limit > 0 && lock(&self.buffer).len() == self.buffer_limit {
            if self.flush_on_overflow {
                self.flush()?;
            } else {
                lock(&self.buffer).pop_front();
            }
        }
        if self.base.has_processors() {
            record = self.base.process_record(record)?;
        }
        lock(&self.buffer).push_back(record);
        Ok(!self.base.get_bubble())
    }

    fn close(&self) -> Result<(), Thrown> {
        self.flush()?;
        self.nested().close()
    }

    fn reset(&self) {
        // PHP lets a flush error go to the caller; reset() returns
        // nothing here, so the records that failed are dropped.
        let _ = self.flush();
        self.base.reset_processors();
        self.nested().reset();
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        Some(self)
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        Some(self)
    }
}

impl ProcessableHandlerInterface for BufferHandler {
    fn push_processor(&self, processor: SharedProcessor) {
        self.base.push_processor(processor);
    }

    fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        self.base.pop_processor()
    }
}

impl FormattableHandlerInterface for BufferHandler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        nested::set_formatter(&*self.nested(), formatter)
    }

    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        nested::get_formatter(&*self.nested())
    }
}

impl Drop for BufferHandler {
    /// PHP's shutdown function, registered by the first record:
    /// `close()`. Its errors cannot go anywhere.
    fn drop(&mut self) {
        if self.initialized.load(Ordering::Relaxed) {
            let _ = self.close();
        }
    }
}
