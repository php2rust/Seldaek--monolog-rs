//! DeduplicationHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/DeduplicationHandlerTest.php

//! PHP's tests share one store file, in this order. Here each test has
//! its own store, and a test that needs an earlier test's store runs that
//! test's steps first.

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(unix)]
use nix::unistd::geteuid;
use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_seldaek_monolog::handler::{
    DeduplicationHandler, DeduplicationOptions, HandlerInterface, TestHandler,
};
use php2rs_seldaek_monolog::{JsonSerializableDateTimeImmutable, Level, LogRecord};
use rstest::{fixture, rstest};
use tempfile::TempDir;

use crate::support::{Record, get_record, test_handler};

/// A directory for the store, removed after the test
/// (`tearDownAfterClass()`).
#[fixture]
fn dir() -> TempDir {
    tempfile::tempdir().unwrap()
}

/// `sys_get_temp_dir().'/monolog_dedup.log'`.
fn store(dir: &Path) -> PathBuf {
    dir.join("monolog_dedup.log")
}

/// `new DeduplicationHandler($test, $store, Level::Debug)`.
fn handler(test: &Arc<TestHandler>, dir: &Path) -> DeduplicationHandler {
    DeduplicationHandler::new(
        test.clone(),
        DeduplicationOptions {
            store: Some(store(dir)),
            level: Level::Debug.into(),
            ..DeduplicationOptions::default()
        },
    )
    .unwrap()
}

/// `getRecord($level, datetime: new \DateTimeImmutable($modifier))`.
fn record_at(level: Level, modifier: &str) -> LogRecord {
    Record {
        level,
        datetime: Some(JsonSerializableDateTimeImmutable::from_date(
            true,
            DateTimeImmutable::new(modifier, None).unwrap(),
        )),
        ..Record::default()
    }
    .build()
}

/// The steps of `testFlushPassthruIfEmptyLog`, which fill the store.
fn flush_empty_log(dir: &Path) -> Arc<TestHandler> {
    let test = test_handler();
    let handler = handler(&test, dir);
    handler.handle(get_record(Level::Error, "Foo:bar")).unwrap();
    handler
        .handle(get_record(Level::Critical, "Foo\nbar"))
        .unwrap();
    handler.flush().unwrap();
    test
}

#[rstest]
fn testFlushPassthruIfAllRecordsUnderTrigger(dir: TempDir) {
    let test = test_handler();
    let handler = handler(&test, dir.path());
    handler.handle(get_record(Level::Debug, "test")).unwrap();
    handler.handle(get_record(Level::Info, "test")).unwrap();
    handler.flush().unwrap();
    assert!(test.has_records(Level::Info).unwrap());
    assert!(test.has_records(Level::Debug).unwrap());
    assert!(!test.has_records(Level::Warning).unwrap());
}

#[rstest]
fn testFlushPassthruIfEmptyLog(dir: TempDir) {
    let test = flush_empty_log(dir.path());
    assert!(test.has_records(Level::Error).unwrap());
    assert!(test.has_records(Level::Critical).unwrap());
    assert!(!test.has_records(Level::Warning).unwrap());
}

#[rstest]
fn testFlushSkipsIfLogExists(dir: TempDir) {
    flush_empty_log(dir.path());
    let test = test_handler();
    let handler = handler(&test, dir.path());
    handler.handle(get_record(Level::Error, "Foo:bar")).unwrap();
    handler
        .handle(get_record(Level::Critical, "Foo\nbar"))
        .unwrap();
    handler.flush().unwrap();
    assert!(!test.has_records(Level::Error).unwrap());
    assert!(!test.has_records(Level::Critical).unwrap());
    assert!(!test.has_records(Level::Warning).unwrap());
}

#[rstest]
fn testFlushPassthruIfLogTooOld(dir: TempDir) {
    flush_empty_log(dir.path());
    let test = test_handler();
    let handler = handler(&test, dir.path());
    handler
        .handle(record_at(Level::Error, "+62seconds"))
        .unwrap();
    handler
        .handle(record_at(Level::Critical, "+62seconds"))
        .unwrap();
    handler.flush().unwrap();
    assert!(test.has_records(Level::Error).unwrap());
    assert!(test.has_records(Level::Critical).unwrap());
    assert!(!test.has_records(Level::Warning).unwrap());
}

/// `$record->datetime->getTimestamp()`.
const fn timestamp(record: &LogRecord) -> i64 {
    record.datetime.date().get_timestamp()
}

#[rstest]
fn testGcOldLogs(dir: TempDir) {
    let test = test_handler();
    let handler = handler(&test, dir.path());
    let record = record_at(Level::Error, "-1day -10seconds");
    handler.handle(record.clone()).unwrap();
    let record2 = record_at(Level::Critical, "-1day -10seconds");
    handler.handle(record2.clone()).unwrap();
    let record3 = record_at(Level::Critical, "-30seconds");
    handler.handle(record3.clone()).unwrap();
    handler.flush().unwrap();
    assert_eq!(
        fs::read_to_string(store(dir.path())).unwrap(),
        format!(
            "{}:ERROR:test\n{}:CRITICAL:test\n{}:CRITICAL:test\n",
            timestamp(&record),
            timestamp(&record2),
            timestamp(&record3)
        )
    );
    assert!(test.has_records(Level::Error).unwrap());
    assert!(test.has_records(Level::Critical).unwrap());
    assert!(!test.has_records(Level::Warning).unwrap());

    test.clear();
    assert!(!test.has_records(Level::Error).unwrap());
    assert!(!test.has_records(Level::Critical).unwrap());

    let record = get_record(Level::Error, "test");
    handler.handle(record.clone()).unwrap();
    let record2 = get_record(Level::Critical, "test");
    handler.handle(record2.clone()).unwrap();
    handler.flush().unwrap();
    assert_eq!(
        fs::read_to_string(store(dir.path())).unwrap(),
        format!(
            "{}:CRITICAL:test\n{}:ERROR:test\n{}:CRITICAL:test\n",
            timestamp(&record3),
            timestamp(&record),
            timestamp(&record2)
        )
    );
    assert!(test.has_records(Level::Error).unwrap());
    assert!(test.has_records(Level::Critical).unwrap());
    assert!(!test.has_records(Level::Warning).unwrap());
}

#[rstest]
fn testFutureDatedEntriesDoNotSuppressRecords(dir: TempDir) {
    fs::write(store(dir.path()), "9999999999:ERROR:test\n").unwrap();

    let test = test_handler();
    let handler = handler(&test, dir.path());
    handler.handle(get_record(Level::Error, "test")).unwrap();
    handler.flush().unwrap();

    assert!(test.has_records(Level::Error).unwrap());
}

/// `new DeduplicationHandler($test)`.
fn default_handler(test: &Arc<TestHandler>) -> DeduplicationHandler {
    DeduplicationHandler::new(test.clone(), DeduplicationOptions::default()).unwrap()
}

#[test]
fn testDefaultStoreIsSpecificToTheCurrentUser() {
    #[cfg(unix)]
    let uid = geteuid().as_raw();
    #[cfg(not(unix))]
    let uid = 0;
    let handler = default_handler(&test_handler());
    let store = handler.deduplication_store().to_string_lossy();
    assert!(store.ends_with(&format!("-{uid}.log")), "{store}");
}

/// Making a symbolic link needs a special right on Windows.
#[cfg(unix)]
#[rstest]
fn testDefaultStoreIsNotUsedWhenItIsASymlink(dir: TempDir) {
    let test = test_handler();
    let handler = default_handler(&test);
    let store = handler.deduplication_store();
    let target = dir.path().join("monolog_dedup_target.log");
    fs::write(&target, "").unwrap();
    let _ = fs::remove_file(store);
    symlink(&target, store).unwrap();

    handler.handle(get_record(Level::Error, "test")).unwrap();
    let flushed = handler.flush();
    fs::remove_file(store).unwrap();
    flushed.unwrap();

    assert_eq!(
        (true, ""),
        (
            test.has_records(Level::Error).unwrap(),
            fs::read_to_string(&target).unwrap().as_str()
        )
    );
}
