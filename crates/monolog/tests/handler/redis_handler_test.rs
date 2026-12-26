//! RedisHandlerTest.php at monolog/monolog e371dd28. The Predis and
//! phpredis mocks are one `redis_test::MockRedisConnection`, which
//! checks the commands the handler sends; the Predis and phpredis cases
//! of a test send the same commands here.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/RedisHandlerTest.php

use std::sync::Arc;

use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::formatter::LineFormatter;
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, RedisHandler,
};
use redis::Value;
use redis_test::{MockCmd, MockRedisConnection};
use rstest::rstest;

use crate::support::get_record;

/// `new RedisHandler($redis, 'key', ...)` with a `%message%` formatter.
fn handler(redis: &MockRedisConnection, cap_size: i64) -> RedisHandler {
    let handler =
        RedisHandler::new(Box::new(redis.clone()), "key", Level::Debug, true, cap_size).unwrap();
    handler
        .set_formatter(Arc::new(LineFormatter::new(Some("%message%"), None)))
        .unwrap();
    handler
}

#[rstest]
#[case::predis()]
#[case::redis()]
fn testConstructorShouldWorkWithPredis() {
    let redis = MockRedisConnection::new([]);
    assert!(RedisHandler::new(Box::new(redis), "key", Level::Debug, true, 0).is_ok());
}

#[rstest]
#[case::predis()]
#[case::redis()]
fn testPredisHandle() {
    let redis = MockRedisConnection::new([MockCmd::new(
        redis::cmd("RPUSH").arg("key").arg("test"),
        Ok(1),
    )]);

    handler(&redis, 0)
        .handle(get_record(Level::Warning, "test"))
        .unwrap();

    assert!(redis.is_empty());
}

#[rstest]
#[case::predis()]
#[case::redis()]
fn testPredisHandleCapped() {
    let redis = MockRedisConnection::new([MockCmd::with_values(
        redis::pipe()
            .atomic()
            .rpush("key", "test")
            .ignore()
            .ltrim("key", -10, -1)
            .ignore(),
        Ok(vec![Value::Array(vec![Value::Int(1), Value::Okay])]),
    )]);

    handler(&redis, 10)
        .handle(get_record(Level::Warning, "test"))
        .unwrap();

    assert!(redis.is_empty());
}
