//! `RedisPubSubHandler`: publishes each record on a Redis channel.
//!
//! PHP takes a Predis client or a phpredis `Redis` object; here it is
//! any connection of the `redis` crate.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/RedisPubSubHandler.php

use std::fmt;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::{Thrown, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use super::redis_handler::{RedisConnection, redis_error};
use crate::formatter::LineFormatter;
use crate::shared::lock;
use crate::{LevelSpec, LogRecord, SharedFormatter, shared};

/// `RedisPubSubHandler`: publishes each record on a Redis channel.
pub struct RedisPubSubHandler {
    base: AbstractHandler,
    redis_client: Mutex<RedisConnection>,
    channel_key: String,
}

impl fmt::Debug for RedisPubSubHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RedisPubSubHandler")
            .field("base", &self.base)
            .field("channel_key", &self.channel_key)
            .finish_non_exhaustive()
    }
}

impl RedisPubSubHandler {
    /// `new RedisPubSubHandler($redis, $key, $level, $bubble)`.
    pub fn new(
        redis: RedisConnection,
        key: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            redis_client: Mutex::new(redis),
            channel_key: key.to_owned(),
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `close()`: nothing to close.
    #[expect(
        clippy::unnecessary_wraps,
        clippy::unused_self,
        reason = "the HandlerInterface signature"
    )]
    const fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }
}

impl AbstractProcessingHandler for RedisPubSubHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(LineFormatter::default()))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let formatted = ops::to_string(&record.formatted)?;
        let mut client = lock(&self.redis_client);
        redis::cmd("PUBLISH")
            .arg(&self.channel_key)
            .arg(formatted.as_bytes())
            .exec(&mut **client)
            .map_err(|error| redis_error(&error))
    }
}

processing_handler!(RedisPubSubHandler, reset = reset_handler);
