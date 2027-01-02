//! `#[WithMonologChannel]`: the channel of a service's logger.
//!
//! Upstream: monolog/monolog src/Monolog/Attribute/WithMonologChannel.php

/// `WithMonologChannel`: the channel of a service's logger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithMonologChannel {
    /// `$channel`.
    pub channel: String,
}

impl WithMonologChannel {
    /// `new WithMonologChannel($channel)`.
    pub fn new(channel: &str) -> Self {
        Self {
            channel: channel.to_owned(),
        }
    }
}
