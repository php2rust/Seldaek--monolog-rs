//! LoggerTest.php at monolog/monolog e371dd28. Names and assertions are
//! PHPUnit's. PHPUnit mocks are small handlers that count their calls.
//! `testSetHandlers`' keyed array is a list here (Rust has no keys).
//!
//! Upstream: monolog/monolog tests/Monolog/LoggerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::date::{
    DateTimeImmutable, DateTimeZone, date_default_timezone_set,
};
use php2rs_compatibility_tools::value::{PhpArray, Thrown};
use php2rs_php_fig_log::{Context, LoggerInterface};
use php2rs_seldaek_monolog::handler::{
    BufferHandler, FingersCrossedHandler, GroupHandler, HandlerInterface,
    ProcessableHandlerInterface, TestHandler,
};
use php2rs_seldaek_monolog::processor::{self, ProcessorInterface, UidProcessor};
use php2rs_seldaek_monolog::{
    ClockInterface, ClockNow, ExceptionHandler, JsonSerializableDateTimeImmutable, Level,
    LevelSpec, LogRecord, Logger, SharedHandler, SharedProcessor,
};
use rstest::rstest;

/// A PHPUnit mock of `HandlerInterface`: fixed answers, counted calls.
#[derive(Default)]
struct MockHandler {
    is_handling: bool,
    handle: Option<bool>,
    throws: Option<&'static str>,
    is_handling_calls: AtomicUsize,
    handle_calls: AtomicUsize,
}

impl MockHandler {
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the two return values of the PHPUnit mock: isHandling() and handle()"
    )]
    fn new(is_handling: bool, handle: bool) -> Arc<Self> {
        Arc::new(Self {
            is_handling,
            handle: Some(handle),
            ..Self::default()
        })
    }

    fn is_handling_calls(&self) -> usize {
        self.is_handling_calls.load(Ordering::SeqCst)
    }

    fn handle_calls(&self) -> usize {
        self.handle_calls.load(Ordering::SeqCst)
    }
}

impl HandlerInterface for MockHandler {
    fn is_handling(&self, _: &LogRecord) -> bool {
        self.is_handling_calls.fetch_add(1, Ordering::SeqCst);
        self.is_handling
    }

    fn handle(&self, _: LogRecord) -> Result<bool, Thrown> {
        self.handle_calls.fetch_add(1, Ordering::SeqCst);
        if let Some(message) = self.throws {
            return Err(Thrown::new("Exception", message, 0));
        }
        Ok(self.handle.unwrap_or(false))
    }
}

/// `LoggingHandler`: logs while it handles.
struct LoggingHandler(Weak<Logger>);

impl HandlerInterface for LoggingHandler {
    fn is_handling(&self, _: &LogRecord) -> bool {
        true
    }

    fn handle(&self, _: LogRecord) -> Result<bool, Thrown> {
        if let Some(logger) = self.0.upgrade() {
            logger.debug("Log triggered while logging", Context::new());
        }
        Ok(false)
    }
}

fn test_handler() -> Arc<TestHandler> {
    Arc::new(TestHandler::default())
}

fn identity() -> SharedProcessor {
    Arc::new(processor::from_fn(Ok))
}

fn same(a: &SharedHandler, b: &SharedHandler) -> bool {
    Arc::ptr_eq(a, b)
}

#[test]
fn testGetName() {
    let logger = Logger::new("foo");
    assert_eq!("foo", logger.get_name());
}

#[test]
fn testWithName() {
    let handler: SharedHandler = test_handler();
    let first = Logger::with("first", vec![handler.clone()], vec![], None, None);
    let second = first.with_name("second");
    assert_eq!("first", first.get_name());
    assert_eq!("second", second.get_name());
    assert!(same(&handler, &second.pop_handler().unwrap()));
}

#[rstest]
#[case::debug("debug", Level::Debug)]
#[case::info("info", Level::Info)]
#[case::notice("notice", Level::Notice)]
#[case::warning("warning", Level::Warning)]
#[case::error("error", Level::Error)]
#[case::critical("critical", Level::Critical)]
#[case::alert("alert", Level::Alert)]
#[case::emergency("emergency", Level::Emergency)]
fn testConvertPSR3ToMonologLevel(#[case] name: &str, #[case] level: Level) {
    assert_eq!(Logger::to_monolog_level(name).unwrap(), level);
}

#[rstest]
#[case::rfc7(7, 100)]
#[case::rfc6(6, 200)]
#[case::rfc5(5, 250)]
#[case::rfc4(4, 300)]
#[case::rfc3(3, 400)]
#[case::rfc2(2, 500)]
#[case::rfc1(1, 550)]
#[case::rfc0(0, 600)]
fn testConvertRFC5424ToMonologLevelInAddRecordAndLog(#[case] rfc5424: i64, #[case] monolog: i64) {
    let logger = Logger::new("test");
    let handler = test_handler();
    logger.push_handler(handler.clone());
    logger
        .add_record(rfc5424, "test", PhpArray::new(), None)
        .unwrap();
    logger.log_record(rfc5424, "test", PhpArray::new()).unwrap();
    let levels: Vec<i64> = handler
        .get_records()
        .iter()
        .map(|r| r.level.value())
        .collect();
    assert_eq!(levels, [monolog, monolog]);
}

#[test]
fn testChannel() {
    let logger = Logger::new("foo");
    let handler = test_handler();
    logger.push_handler(handler.clone());
    logger.warning("test", Context::new());
    assert_eq!("foo", handler.get_records()[0].channel);
}

#[test]
fn testLogPreventsCircularLogging() {
    let logger = Arc::new(Logger::new("LoggerTest::testLogPreventsCircularLogging"));
    let test_handler = test_handler();
    logger.push_handler(Arc::new(LoggingHandler(Arc::downgrade(&logger))));
    logger.push_handler(test_handler.clone());
    logger
        .add_record(Level::Alert, "test", PhpArray::new(), None)
        .unwrap();
    let names: Vec<&str> = test_handler
        .get_records()
        .iter()
        .map(|r| r.level.get_name())
        .collect();
    assert_eq!(names, ["ALERT", "DEBUG", "WARNING"]);
}

#[test]
fn testLog() {
    let logger = Logger::new("LoggerTest::testLog");
    let handler = MockHandler::new(true, false);
    logger.push_handler(handler.clone());
    assert!(
        logger
            .add_record(Level::Warning, "test", PhpArray::new(), None)
            .unwrap()
    );
    assert_eq!(
        (handler.is_handling_calls(), handler.handle_calls()),
        (0, 1)
    );
}

#[test]
fn testLogAlwaysHandledIfNoProcessorsArePresent() {
    let logger = Logger::new("LoggerTest::testLogAlwaysHandledIfNoProcessorsArePresent");
    let handler = MockHandler::new(false, false);
    logger.push_handler(handler.clone());
    assert!(
        logger
            .add_record(Level::Warning, "test", PhpArray::new(), None)
            .unwrap()
    );
    assert_eq!(
        (handler.is_handling_calls(), handler.handle_calls()),
        (0, 1)
    );
}

#[test]
fn testLogNotHandledIfProcessorsArePresent() {
    let logger = Logger::new("LoggerTest::testLogNotHandledIfProcessorsArePresent");
    let handler = MockHandler::new(false, false);
    logger.push_processor(identity());
    logger.push_handler(handler.clone());
    assert!(
        !logger
            .add_record(Level::Warning, "test", PhpArray::new(), None)
            .unwrap()
    );
    assert_eq!(
        (handler.is_handling_calls(), handler.handle_calls()),
        (1, 0)
    );
}

#[test]
fn testHandlersInCtor() {
    let handler1: SharedHandler = test_handler();
    let handler2: SharedHandler = test_handler();
    let logger = Logger::with(
        "LoggerTest::testHandlersInCtor",
        vec![handler1.clone(), handler2.clone()],
        vec![],
        None,
        None,
    );
    assert!(same(&handler1, &logger.pop_handler().unwrap()));
    assert!(same(&handler2, &logger.pop_handler().unwrap()));
}

#[test]
fn testProcessorsInCtor() {
    let processor1 = identity();
    let processor2 = identity();
    let logger = Logger::with(
        "LoggerTest::testProcessorsInCtor",
        vec![],
        vec![processor1.clone(), processor2.clone()],
        None,
        None,
    );
    assert!(Arc::ptr_eq(&processor1, &logger.pop_processor().unwrap()));
    assert!(Arc::ptr_eq(&processor2, &logger.pop_processor().unwrap()));
}

#[test]
fn testPushPopHandler() {
    let logger = Logger::new("LoggerTest::testPushPopHandler");
    let handler1: SharedHandler = test_handler();
    let handler2: SharedHandler = test_handler();
    logger.push_handler(handler1.clone());
    logger.push_handler(handler2.clone());
    assert!(same(&handler2, &logger.pop_handler().unwrap()));
    assert!(same(&handler1, &logger.pop_handler().unwrap()));
    assert_eq!(
        logger.pop_handler().err().map(|e| e.class).as_deref(),
        Some("LogicException")
    );
}

#[test]
fn testSetHandlers() {
    let logger = Logger::new("LoggerTest::testSetHandlers");
    let handler1: SharedHandler = test_handler();
    let handler2: SharedHandler = test_handler();
    logger.push_handler(handler1.clone());
    logger.set_handlers(vec![handler2.clone()]);
    let handlers = logger.get_handlers();
    assert!(handlers.len() == 1 && same(&handlers[0], &handler2));
    logger.set_handlers(vec![handler1.clone(), handler2.clone()]);
    let handlers = logger.get_handlers();
    assert!(handlers.len() == 2 && same(&handlers[0], &handler1) && same(&handlers[1], &handler2));
}

#[test]
fn testPushPopProcessor() {
    let logger = Logger::new("LoggerTest::testPushPopProcessor");
    let processor1 = identity();
    let processor2 = identity();
    logger.push_processor(processor1.clone());
    logger.push_processor(processor2.clone());
    assert!(Arc::ptr_eq(&processor2, &logger.pop_processor().unwrap()));
    assert!(Arc::ptr_eq(&processor1, &logger.pop_processor().unwrap()));
    assert_eq!(
        logger.pop_processor().err().map(|e| e.class).as_deref(),
        Some("LogicException")
    );
}

#[test]
fn testProcessorsAreExecuted() {
    let logger = Logger::new("LoggerTest::testProcessorsAreExecuted");
    let handler = test_handler();
    logger.push_handler(handler.clone());
    logger.push_processor(Arc::new(processor::from_fn(|mut record: LogRecord| {
        record.extra.insert("win", true.into());
        Ok(record)
    })));
    logger.error("test", Context::new());
    let record = &handler.get_records()[0];
    assert_eq!(record.extra.get(&"win".into()), Some(&true.into()));
}

/// A processor that counts its calls.
#[derive(Default)]
struct CountingProcessor(AtomicUsize);

impl ProcessorInterface for CountingProcessor {
    fn process(&self, record: LogRecord) -> Result<LogRecord, Thrown> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(record)
    }
}

#[test]
fn testProcessorsAreCalledOnlyOnce() {
    let logger = Logger::new("LoggerTest::testProcessorsAreCalledOnlyOnce");
    logger.push_handler(MockHandler::new(true, true));
    let processor = Arc::new(CountingProcessor::default());
    logger.push_processor(processor.clone());
    logger.error("test", Context::new());
    assert_eq!(processor.0.load(Ordering::SeqCst), 1);
}

#[test]
fn testProcessorsNotCalledWhenNotHandled() {
    let logger = Logger::new("LoggerTest::testProcessorsNotCalledWhenNotHandled");
    let handler = MockHandler::new(false, false);
    logger.push_handler(handler.clone());
    let processor = Arc::new(CountingProcessor::default());
    logger.push_processor(processor.clone());
    logger.alert("test", Context::new());
    assert_eq!(
        (
            handler.is_handling_calls(),
            processor.0.load(Ordering::SeqCst)
        ),
        (1, 0)
    );
}

#[test]
fn testHandlersNotCalledBeforeFirstHandlingWhenProcessorsPresent() {
    let logger =
        Logger::new("LoggerTest::testHandlersNotCalledBeforeFirstHandlingWhenProcessorsPresent");
    logger.push_processor(identity());
    let handler1 = MockHandler::new(false, false);
    logger.push_handler(handler1.clone());
    let handler2 = MockHandler::new(true, false);
    logger.push_handler(handler2.clone());
    let handler3 = MockHandler::new(false, false);
    logger.push_handler(handler3.clone());
    logger.debug("test", Context::new());
    let calls =
        [&handler1, &handler2, &handler3].map(|h| (h.is_handling_calls(), h.handle_calls()));
    assert_eq!(calls, [(0, 1), (1, 1), (1, 0)]);
}

#[test]
fn testHandlersNotCalledBeforeFirstHandlingWhenProcessorsPresentWithAssocArray() {
    let handler1 = MockHandler::new(false, false);
    let handler2 = MockHandler::new(true, false);
    let handler3 = MockHandler::new(false, false);
    let logger = Logger::with(
        "LoggerTest::testHandlersNotCalledBeforeFirstHandlingWhenProcessorsPresentWithAssocArray",
        vec![handler3.clone(), handler2.clone(), handler1.clone()],
        vec![],
        None,
        None,
    );
    logger.push_processor(identity());
    logger.debug("test", Context::new());
    let calls =
        [&handler1, &handler2, &handler3].map(|h| (h.is_handling_calls(), h.handle_calls()));
    assert_eq!(calls, [(0, 1), (1, 1), (1, 0)]);
}

#[test]
fn testBubblingWhenTheHandlerReturnsFalse() {
    let logger = Logger::new("LoggerTest::testBubblingWhenTheHandlerReturnsFalse");
    let handler1 = MockHandler::new(true, false);
    logger.push_handler(handler1.clone());
    let handler2 = MockHandler::new(true, false);
    logger.push_handler(handler2.clone());
    logger.debug("test", Context::new());
    assert_eq!((handler1.handle_calls(), handler2.handle_calls()), (1, 1));
}

#[test]
fn testNotBubblingWhenTheHandlerReturnsTrue() {
    let logger = Logger::new("LoggerTest::testNotBubblingWhenTheHandlerReturnsTrue");
    let handler1 = MockHandler::new(true, false);
    logger.push_handler(handler1.clone());
    let handler2 = MockHandler::new(true, true);
    logger.push_handler(handler2.clone());
    logger.debug("test", Context::new());
    assert_eq!((handler1.handle_calls(), handler2.handle_calls()), (0, 1));
}

#[test]
fn testIsHandling() {
    let logger = Logger::new("LoggerTest::testIsHandling");
    logger.push_handler(MockHandler::new(false, false));
    assert!(!logger.is_handling(Level::Debug).unwrap());
    logger.push_handler(MockHandler::new(true, false));
    assert!(logger.is_handling(Level::Debug).unwrap());
}

#[rstest]
#[case::debug(Level::Debug)]
#[case::info(Level::Info)]
#[case::notice(Level::Notice)]
#[case::warning(Level::Warning)]
#[case::error(Level::Error)]
#[case::critical(Level::Critical)]
#[case::alert(Level::Alert)]
#[case::emergency(Level::Emergency)]
fn testLogMethods(#[case] expected_level: Level) {
    let logger = Logger::new("foo");
    let handler = test_handler();
    logger.push_handler(handler.clone());
    let method: fn(&Logger, &str, Context) = match expected_level {
        Level::Debug => LoggerInterface::debug,
        Level::Info => LoggerInterface::info,
        Level::Notice => LoggerInterface::notice,
        Level::Warning => LoggerInterface::warning,
        Level::Error => LoggerInterface::error,
        Level::Critical => LoggerInterface::critical,
        Level::Alert => LoggerInterface::alert,
        Level::Emergency => LoggerInterface::emergency,
    };
    method(&logger, "test", Context::new());
    assert_eq!(expected_level, handler.get_records()[0].level);
}

#[rstest]
#[case::utc("UTC")]
#[case::new_york("America/New_York")]
#[case::tokyo("Asia/Tokyo")]
#[case::kathmandu("Asia/Kathmandu")]
fn testSetTimezone(#[case] tz: &str) {
    let tz = DateTimeZone::new(tz).unwrap();
    let logger = Logger::new("foo");
    logger.set_timezone(tz.clone());
    let handler = test_handler();
    logger.push_handler(handler.clone());
    logger.info("test", Context::new());
    assert_eq!(tz, handler.get_records()[0].datetime.get_timezone());
}

#[rstest]
#[case::with_microseconds(true)]
#[case::without_microseconds(false)]
fn testTimezoneIsRespectedInUTC(#[case] microseconds: bool) {
    let logger = Logger::new("foo");
    logger.use_microsecond_timestamps(microseconds);
    let tz = DateTimeZone::new("America/New_York").unwrap();
    logger.set_timezone(tz.clone());
    let handler = test_handler();
    logger.push_handler(handler.clone());
    let dt = DateTimeImmutable::now().set_timezone(&tz);
    logger.info("test", Context::new());
    let record = &handler.get_records()[0];
    assert_eq!(
        (tz.get_name(), dt.format("Y/m/d H:i")),
        (
            record.datetime.get_timezone().get_name(),
            record.datetime.format("Y/m/d H:i")
        )
    );
}

/// A PSR-20 clock that always gives the same time.
struct FixedClock(ClockNow);

impl ClockInterface for FixedClock {
    fn now(&self) -> ClockNow {
        self.0.clone()
    }
}

fn clock(now: &DateTimeImmutable) -> Arc<FixedClock> {
    Arc::new(FixedClock(ClockNow::Date(now.clone())))
}

fn utc(text: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(text, Some(&DateTimeZone::utc())).unwrap()
}

#[test]
fn testClockPassedToTheConstructorTimestampsRecords() {
    let now = utc("2024-03-05 11:22:33.456789");
    let handler = test_handler();
    let logger = Logger::with(
        "foo",
        vec![handler.clone()],
        vec![],
        Some(DateTimeZone::utc()),
        Some(clock(&now)),
    );
    logger.info("test", Context::new());
    assert_eq!(
        now.format("U.u"),
        handler.get_records()[0].datetime.format("U.u")
    );
}

#[test]
fn testClockCanBeSetAndUnsetAtRuntime() {
    let now = utc("2024-03-05 11:22:33.456789");
    let handler = test_handler();
    let logger = Logger::with("foo", vec![handler.clone()], vec![], None, None);
    assert!(logger.get_clock().is_none());
    let clock: Arc<dyn ClockInterface> = clock(&now);
    logger.set_clock(Some(clock.clone()));
    assert!(Arc::ptr_eq(&clock, &logger.get_clock().unwrap()));
    logger.info("from the clock", Context::new());
    logger.set_clock(None);
    assert!(logger.get_clock().is_none());
    logger.info("from the engine", Context::new());
    let records = handler.get_records();
    assert_eq!(now.format("U.u"), records[0].datetime.format("U.u"));
    assert_ne!(now.format("U.u"), records[1].datetime.format("U.u"));
}

#[test]
fn testClockInstantIsRenderedInTheLoggerTimezone() {
    let now = utc("2024-03-05 11:22:33.456789");
    let tz = DateTimeZone::new("America/New_York").unwrap();
    let handler = test_handler();
    let logger = Logger::with(
        "foo",
        vec![handler.clone()],
        vec![],
        Some(tz.clone()),
        Some(clock(&now)),
    );
    logger.info("test", Context::new());
    let record = &handler.get_records()[0];
    assert_eq!(
        (
            tz.get_name(),
            now.format("U.u"),
            "2024-03-05 06:22:33.456789".to_owned()
        ),
        (
            record.datetime.get_timezone().get_name(),
            record.datetime.format("U.u"),
            record.datetime.format("Y-m-d H:i:s.u")
        )
    );
}

#[rstest]
#[case::no_microseconds("2024-01-01 00:00:00.000000", "UTC", "UTC")]
#[case::one_microsecond("2024-06-01 08:00:00.000001", "UTC", "UTC")]
#[case::last_microsecond_of_the_second("2024-06-01 08:00:00.999999", "UTC", "UTC")]
#[case::the_epoch_itself("@0", "UTC", "UTC")]
#[case::before_the_epoch("1950-01-02 03:04:05.123456", "UTC", "Europe/Paris")]
#[case::ambiguous_hour_of_a_DST_fall_back(
    "2024-10-27 02:30:00.500000",
    "Europe/Paris",
    "Europe/Paris"
)]
#[case::clock_ticking_in_another_timezone("2024-06-01 08:00:00.000001", "-04:30", "Europe/Paris")]
fn testClockInstantIsReproducedExactly(
    #[case] instant: &str,
    #[case] instant_zone: &str,
    #[case] logger_timezone: &str,
) {
    let zone = DateTimeZone::new(instant_zone).unwrap();
    let instant = DateTimeImmutable::new(instant, Some(&zone)).unwrap();
    let handler = test_handler();
    let logger = Logger::with(
        "foo",
        vec![handler.clone()],
        vec![],
        Some(DateTimeZone::new(logger_timezone).unwrap()),
        Some(clock(&instant)),
    );
    logger.info("test", Context::new());
    let record = &handler.get_records()[0];
    assert_eq!(
        (instant.format("U.u"), logger_timezone.to_owned()),
        (
            record.datetime.format("U.u"),
            record.datetime.get_timezone().get_name()
        )
    );
}

#[test]
fn testClockReturningTheMonologTypeIsUsedAsIs() {
    let now = JsonSerializableDateTimeImmutable::new(
        true,
        Some(&DateTimeZone::new("Asia/Tokyo").unwrap()),
    );
    let handler = test_handler();
    let logger = Logger::with(
        "foo",
        vec![handler.clone()],
        vec![],
        Some(DateTimeZone::utc()),
        Some(Arc::new(FixedClock(ClockNow::Monolog(now.clone())))),
    );
    logger.info("test", Context::new());
    assert_eq!(now, handler.get_records()[0].datetime);
}

#[test]
fn testClockDoesNotOverrideAnExplicitDateTime() {
    let clock_now = utc("2024-03-05 11:22:33.456789");
    let handler = test_handler();
    let logger = Logger::with(
        "foo",
        vec![handler.clone()],
        vec![],
        Some(DateTimeZone::utc()),
        Some(clock(&clock_now)),
    );
    let explicit = JsonSerializableDateTimeImmutable::new(true, Some(&DateTimeZone::utc()));
    logger
        .add_record(Level::Info, "test", PhpArray::new(), Some(explicit.clone()))
        .unwrap();
    assert_eq!(explicit, handler.get_records()[0].datetime);
}

#[test]
fn testClockIsUsedWhenMicrosecondTimestampsAreDisabled() {
    let now = utc("2024-03-05 11:22:33.456789");
    let handler = test_handler();
    let logger = Logger::with(
        "foo",
        vec![handler.clone()],
        vec![],
        Some(DateTimeZone::utc()),
        Some(clock(&now)),
    );
    logger.use_microsecond_timestamps(false);
    logger.info("test", Context::new());
    let record = &handler.get_records()[0];
    assert_eq!(
        (now.format("U.u"), "2024-03-05T11:22:33+00:00".to_owned()),
        (
            record.datetime.format("U.u"),
            record.datetime.json_serialize()
        )
    );
}

/// A handler that keeps the record `isHandling()` saw.
#[derive(Default)]
struct SeeingHandler(Mutex<Option<LogRecord>>);

impl HandlerInterface for SeeingHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        *self.0.lock().unwrap() = Some(record.clone());
        true
    }

    fn handle(&self, _: LogRecord) -> Result<bool, Thrown> {
        Ok(true)
    }
}

#[test]
fn testClockIsUsedByIsHandling() {
    let now = utc("2024-03-05 11:22:33.456789");
    let handler = Arc::new(SeeingHandler::default());
    let logger = Logger::with(
        "foo",
        vec![handler.clone()],
        vec![],
        Some(DateTimeZone::utc()),
        Some(clock(&now)),
    );
    assert!(logger.is_handling(Level::Info).unwrap());
    let seen = handler.0.lock().unwrap().clone().unwrap();
    assert_eq!(now.format("U.u"), seen.datetime.format("U.u"));
}

#[rstest]
#[case::with_microseconds(true, "Y-m-d\\TH:i:s.uP")]
#[case::without_microseconds(false, "Y-m-d\\TH:i:sP")]
fn testUseMicrosecondTimestamps(#[case] micro: bool, #[case] assert_format: &str) {
    let logger = Logger::new("foo");
    logger.use_microsecond_timestamps(micro);
    let handler = test_handler();
    logger.push_handler(handler.clone());
    logger.info("test", Context::new());
    let record = &handler.get_records()[0];
    // assertNotSame('000000', ...) for both: the instant keeps its
    // microseconds (a 1 in 10^6 chance of a false failure, as in PHP).
    assert_ne!("000000", record.datetime.format("u"));
    assert_eq!(
        record.datetime.format(assert_format),
        record.datetime.to_string()
    );
}

#[test]
fn testProcessorsDoNotInterfereBetweenHandlers() {
    let logger = Logger::new("foo");
    let t1 = test_handler();
    let t2 = test_handler();
    logger.push_handler(t1.clone());
    logger.push_handler(t2.clone());
    ProcessableHandlerInterface::push_processor(
        &*t1,
        Arc::new(processor::from_fn(|mut record: LogRecord| {
            record.extra.insert("foo", "bar".into());
            Ok(record)
        })),
    );
    logger.error("Foo", Context::new());
    assert!(t2.get_records()[0].extra.is_empty());
}

#[test]
fn testSetExceptionHandler() {
    let logger = Logger::new("LoggerTest::testSetExceptionHandler");
    assert!(logger.get_exception_handler().is_none());
    let callback: ExceptionHandler = Arc::new(|_, _| {});
    logger.set_exception_handler(Some(callback.clone()));
    assert!(Arc::ptr_eq(
        &callback,
        &logger.get_exception_handler().unwrap()
    ));
}

fn throwing_handler() -> Arc<MockHandler> {
    Arc::new(MockHandler {
        is_handling: true,
        throws: Some("Some handler exception"),
        ..MockHandler::default()
    })
}

#[test]
fn testDefaultHandleException() {
    let logger = Logger::new("LoggerTest::testDefaultHandleException");
    logger.push_handler(throwing_handler());
    let error = logger
        .add_record(Level::Info, "test", PhpArray::new(), None)
        .unwrap_err();
    assert_eq!(error.class, "Exception");
}

#[test]
fn testCustomHandleException() {
    let logger = Logger::new("LoggerTest::testCustomHandleException");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    logger.set_exception_handler(Some(Arc::new(move |e: &Thrown, record: &LogRecord| {
        sink.lock().unwrap().push((
            e.message.to_string_lossy().into_owned(),
            record.message.clone(),
        ));
    })));
    logger.push_handler(throwing_handler());
    logger.info("test", Context::new());
    assert_eq!(
        *seen.lock().unwrap(),
        [("Some handler exception".to_owned(), "test".to_owned())]
    );
}

#[rstest]
#[case::with_microseconds(true)]
#[case::without_microseconds(false)]
fn testLogWithDateTime(#[case] microseconds: bool) {
    let logger = Arc::new(Logger::new("LoggerTest::testLogWithDateTime"));
    let test_handler = test_handler();
    logger.push_handler(Arc::new(LoggingHandler(Arc::downgrade(&logger))));
    logger.push_handler(test_handler.clone());
    let datetime = JsonSerializableDateTimeImmutable::new(microseconds, None)
        .modify("2022-03-04 05:06:07")
        .unwrap();
    logger
        .add_record(
            Level::Debug,
            "test",
            PhpArray::new(),
            Some(datetime.clone()),
        )
        .unwrap();
    let record = &test_handler.get_records()[0];
    assert_eq!(
        datetime.format("Y-m-d H:i:s"),
        record.datetime.format("Y-m-d H:i:s")
    );
}

#[test]
fn testLogCycleDetectionRecoversAfterAbortedCycle() {
    let logger = Arc::new(Logger::new(
        "LoggerTest::testLogCycleDetectionRecoversAfterAbortedCycle",
    ));
    logger.push_handler(Arc::new(LoggingHandler(Arc::downgrade(&logger))));
    let test_handler = test_handler();
    logger.push_handler(test_handler.clone());
    logger.info("first", Context::new());
    logger.info("second", Context::new());
    assert_eq!(6, test_handler.get_records().len());
}

#[rstest]
#[case::with_microseconds(true)]
#[case::without_microseconds(false)]
fn testTimezoneIsRespectedInOtherTimezone(#[case] microseconds: bool) {
    // The default timezone is per thread here, and each test has its own
    // thread.
    date_default_timezone_set("CET");
    let logger = Logger::new("foo");
    logger.use_microsecond_timestamps(microseconds);
    let tz = DateTimeZone::new("America/New_York").unwrap();
    logger.set_timezone(tz.clone());
    let handler = test_handler();
    logger.push_handler(handler.clone());
    let dt = DateTimeImmutable::now().set_timezone(&tz);
    logger.info("test", Context::new());
    let record = &handler.get_records()[0];
    assert_eq!(
        (tz.get_name(), dt.format("Y/m/d H:i")),
        (
            record.datetime.get_timezone().get_name(),
            record.datetime.format("Y/m/d H:i")
        )
    );
}

/// What `testReset` checks after each step: whether the buffers of the
/// buffer and fingers crossed handlers are empty, what the test handler
/// has, and whether the uids changed since the last step.
#[derive(Debug, PartialEq, Eq)]
struct ResetStep {
    /// Whether the buffer and fingers crossed buffers are empty.
    buffers_empty: (bool, bool),
    has_records: Vec<bool>,
    uids_changed: (bool, bool),
}

#[rstest]
fn testReset() {
    let logger = Logger::new("app");

    let test_handler = test_handler();
    test_handler.set_skip_reset(true);
    let buffer_handler = Arc::new(BufferHandler::new(test_handler.clone()));
    let group_handler = Arc::new(GroupHandler::new(vec![buffer_handler.clone()], true));
    let fingers_crossed_handler = Arc::new(FingersCrossedHandler::new(
        group_handler.clone() as SharedHandler
    ));

    logger.push_handler(fingers_crossed_handler.clone());

    let processor_uid1 = Arc::new(UidProcessor::new(10).unwrap());
    let mut uid1 = processor_uid1.get_uid();
    group_handler.push_processor(processor_uid1.clone());

    let processor_uid2 = Arc::new(UidProcessor::new(5).unwrap());
    let mut uid2 = processor_uid2.get_uid();
    logger.push_processor(processor_uid2.clone());

    let mut step = |checks: &[(&str, Level)], infos: bool| {
        let mut has_records: Vec<bool> = checks
            .iter()
            .map(|&(message, level)| test_handler.has_record_that_contains(message, level))
            .collect();
        has_records.push(test_handler.has_records(Level::Info).unwrap() == infos);
        let uids_changed = (
            processor_uid1.get_uid() != uid1,
            processor_uid2.get_uid() != uid2,
        );
        uid1 = processor_uid1.get_uid();
        uid2 = processor_uid2.get_uid();
        ResetStep {
            buffers_empty: (
                buffer_handler.buffered_records().is_empty(),
                fingers_crossed_handler.buffered_records().is_empty(),
            ),
            has_records,
            uids_changed,
        }
    };
    let mut steps = Vec::new();

    logger.debug("debug1", Context::new());
    logger.reset();
    let no_debug = !test_handler.has_records(Level::Debug).unwrap();
    let no_error = !test_handler.has_records(Level::Error).unwrap();
    steps.push(step(&[], false));

    logger.debug("debug2", Context::new());
    logger.error("error2", Context::new());
    logger.reset();
    steps.push(step(
        &[("debug2", Level::Debug), ("error2", Level::Error)],
        false,
    ));

    logger.info("info3", Context::new());
    let info_buffered = (
        !fingers_crossed_handler.buffered_records().is_empty(),
        buffer_handler.buffered_records().is_empty(),
        !test_handler.has_records(Level::Info).unwrap(),
    );
    logger.reset();
    steps.push(step(&[], false));

    logger.notice("notice4", Context::new());
    logger.emergency("emergency4", Context::new());
    logger.reset();
    steps.push(step(
        &[("notice4", Level::Notice), ("emergency4", Level::Emergency)],
        false,
    ));

    let reset = |has_records: Vec<bool>| ResetStep {
        buffers_empty: (true, true),
        has_records,
        uids_changed: (true, true),
    };
    assert_eq!(
        ((no_debug, no_error), info_buffered, steps),
        (
            (true, true),
            (true, true, true),
            vec![
                reset(vec![true]),
                reset(vec![true, true, true]),
                reset(vec![true]),
                reset(vec![true, true, true]),
            ]
        )
    );
}

#[rstest]
#[case::unknown_name("foo".into(), "foo")]
#[case::unknown_numeric_string("42".into(), "42")]
#[case::unknown_integer(42_i64.into(), "42")]
fn testToMonologLevelListsAllLevelNamesAndValuesForUndefinedLevel(
    #[case] level: LevelSpec,
    #[case] level_in_message: &str,
) {
    let thrown = Logger::to_monolog_level(level).unwrap_err();
    assert_eq!(
        format!(
            "Level \"{level_in_message}\" is not defined, use one of: DEBUG, INFO, NOTICE, WARNING, ERROR, CRITICAL, ALERT, EMERGENCY, 100, 200, 250, 300, 400, 500, 550, 600"
        ),
        thrown.message.to_string()
    );
}
