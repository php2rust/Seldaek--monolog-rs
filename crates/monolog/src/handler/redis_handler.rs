//! `RedisHandler`: pushes each record onto a Redis list, optionally
//! capped to the last records.
//!
//! PHP takes a Predis client or a phpredis `Redis` object; here it is
//! any connection of the `redis` crate (`redis::ConnectionLike`). A
//! capped write is one `MULTI`/`EXEC` transaction, as both PHP clients
//! send it.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/RedisHandler.php

use std::fmt;
use std::sync::Mutex;

use php2rs_compatibility_tools::value::{Thrown, ops};
use redis::{ConnectionLike, RedisError};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::formatter::LineFormatter;
use crate::shared::lock;
use crate::{LevelSpec, LogRecord, SharedFormatter, shared};

/// A Redis connection that a handler owns.
pub type RedisConnection = Box<dyn ConnectionLike + Send>;

/// A Redis client error as PHP's exception (phpredis throws a
/// `RedisException`).
pub fn redis_error(error: &RedisError) -> Thrown {
    Thrown::new("RedisException", error.to_string(), 0)
}

/// `RedisHandler`: pushes each record onto a Redis list, optionally capped to
/// the last records.
pub struct RedisHandler {
    base: AbstractHandler,
    redis_client: Mutex<RedisConnection>,
    redis_key: String,
    cap_size: i64,
}

impl fmt::Debug for RedisHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RedisHandler")
            .field("base", &self.base)
            .field("redis_key", &self.redis_key)
            .field("cap_size", &self.cap_size)
            .finish_non_exhaustive()
    }
}

impl RedisHandler {
    /// `new RedisHandler($redis, $key, $level, $bubble, $capSize)`: a
    /// cap size of 0 keeps every record.
    pub fn new(
        redis: RedisConnection,
        key: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
        cap_size: i64,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            redis_client: Mutex::new(redis),
            redis_key: key.to_owned(),
            cap_size,
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// `writeCapped($record)`: `RPUSH` and `LTRIM` to the last
    /// `capSize` records, in one transaction.
    fn write_capped(&self, formatted: &[u8]) -> Result<(), Thrown> {
        let mut client = lock(&self.redis_client);
        redis::pipe()
            .atomic()
            .rpush(&self.redis_key, formatted)
            .ignore()
            .ltrim(
                &self.redis_key,
                isize::try_from(-self.cap_size).unwrap_or(isize::MIN),
                -1,
            )
            .ignore()
            .exec(&mut **client)
            .map_err(|error| redis_error(&error))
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

impl AbstractProcessingHandler for RedisHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn get_default_formatter(&self) -> Result<SharedFormatter, Thrown> {
        Ok(shared(LineFormatter::default()))
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        let formatted = ops::to_string(&record.formatted)?;
        if self.cap_size > 0 {
            return self.write_capped(formatted.as_bytes());
        }
        let mut client = lock(&self.redis_client);
        redis::cmd("RPUSH")
            .arg(&self.redis_key)
            .arg(formatted.as_bytes())
            .exec(&mut **client)
            .map_err(|error| redis_error(&error))
    }
}

processing_handler!(RedisHandler, reset = reset_handler);
