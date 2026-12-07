//! `ResettableInterface`: an object that can go back to its first state,
//! as between two requests of a long-running process.
//!
//! Upstream: monolog/monolog src/Monolog/ResettableInterface.php

/// Resets the object to its first state, for example at the end of a
/// request. Buffers are flushed or emptied, and state that may leak
/// between requests is cleared.
pub trait ResettableInterface {
    /// `reset()`.
    fn reset(&self);
}
