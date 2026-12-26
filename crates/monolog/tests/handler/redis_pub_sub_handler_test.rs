//! RedisPubSubHandlerTest.php at monolog/monolog e371dd28. The Predis
//! and phpredis mocks are one `redis_test::MockRedisConnection`, which
//! checks the commands the handler sends.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/RedisPubSubHandlerTest.php

use std::sync::Arc;

use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::formatter::LineFormatter;
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, RedisPubSubHandler,
};
use redis_test::{MockCmd, MockRedisConnection};
use rstest::rstest;

use crate::support::get_record;

#[rstest]
#[case::predis()]
#[case::redis()]
fn testConstructorShouldWorkWithPredis() {
    let redis = MockRedisConnection::new([]);
    assert!(RedisPubSubHandler::new(Box::new(redis), "key", Level::Debug, true).is_ok());
}

#[rstest]
#[case::predis()]
#[case::redis()]
fn testPredisHandle() {
    let redis = MockRedisConnection::new([MockCmd::new(
        redis::cmd("PUBLISH").arg("key").arg("test"),
        Ok(1),
    )]);
    let handler =
        RedisPubSubHandler::new(Box::new(redis.clone()), "key", Level::Debug, true).unwrap();
    handler
        .set_formatter(Arc::new(LineFormatter::new(Some("%message%"), None)))
        .unwrap();

    handler.handle(get_record(Level::Warning, "test")).unwrap();

    assert!(redis.is_empty());
}
