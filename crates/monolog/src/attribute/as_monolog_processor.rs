//! `#[AsMonologProcessor]`: marks a service as a processor.
//!
//! Upstream: monolog/monolog src/Monolog/Attribute/AsMonologProcessor.php

/// `AsMonologProcessor`: marks a service as a processor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsMonologProcessor {
    /// `$channel`: the logging channel the processor should be pushed to.
    pub channel: Option<String>,
    /// `$handler`: the handler the processor should be pushed to.
    pub handler: Option<String>,
    /// `$method`: the method that processes the records (if the
    /// attribute is used at the class level).
    pub method: Option<String>,
    /// `$priority`: the priority of the processor so the order can be
    /// determined.
    pub priority: Option<i64>,
}

impl AsMonologProcessor {
    /// `new AsMonologProcessor($channel, $handler, $method, $priority)`.
    pub fn new(
        channel: Option<&str>,
        handler: Option<&str>,
        method: Option<&str>,
        priority: Option<i64>,
    ) -> Self {
        Self {
            channel: channel.map(str::to_owned),
            handler: handler.map(str::to_owned),
            method: method.map(str::to_owned),
            priority,
        }
    }
}
