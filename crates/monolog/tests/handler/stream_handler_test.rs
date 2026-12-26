//! StreamHandlerTest.php at monolog/monolog e371dd28. Names and
//! assertions are PHPUnit's. Paths under `sys_get_temp_dir()` are in a
//! temporary directory here.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/StreamHandlerTest.php

use std::sync::{Arc, Mutex};
use std::{env, fs};

use php2rs_compatibility_tools::value;
use php2rs_compatibility_tools::value::stream::{self, Resource};
use php2rs_seldaek_monolog::handler::{
    FormattableHandlerInterface, HandlerInterface, Stream, StreamHandler, StreamHandlerOptions,
    StreamWrite,
};
use php2rs_seldaek_monolog::{Level, LevelSpec};
use rstest::rstest;

use crate::support::{IdentityFormatter, Record, array, get_record, record};

#[test]
fn testWrite() {
    let handle = stream::fopen(b"php://memory", b"a+").unwrap().unwrap();
    let handler = StreamHandler::new(handle.clone()).unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    handler.handle(get_record(Level::Warning, "test2")).unwrap();
    handler.handle(get_record(Level::Warning, "test3")).unwrap();
    stream::fseek(&handle, 0, 0).unwrap();
    let read = stream::fread(&handle, 100).unwrap().unwrap();
    assert_eq!(b"testtest2test3", read.as_bytes());
}

#[test]
fn testCloseKeepsExternalHandlersOpen() {
    let handle = stream::fopen(b"php://memory", b"a+").unwrap().unwrap();
    let handler = StreamHandler::new(handle.clone()).unwrap();
    assert!(handle.is_open());
    handler.close().unwrap();
    assert!(handle.is_open());
}

#[test]
fn testClose() {
    let handler = StreamHandler::new("php://memory").unwrap();
    handler.handle(get_record(Level::Warning, "test")).unwrap();
    let stream = handler.get_stream().unwrap();
    assert!(stream.is_open());
    handler.close().unwrap();
    assert!(!stream.is_open());
}

#[test]
fn testWriteCreatesTheStreamResource() {
    let handler = StreamHandler::new("php://memory").unwrap();
    handler.handle(record()).unwrap();
}

#[test]
fn testWriteLocking() {
    let dir = tempfile::tempdir().unwrap();
    let temp = dir.path().join("monolog_locked_log");
    let handler = StreamHandler::with_options(
        Some(Stream::Url(temp.to_string_lossy().into_owned())),
        StreamHandlerOptions {
            use_locking: true,
            ..StreamHandlerOptions::default()
        },
    )
    .unwrap();
    handler.handle(record()).unwrap();
}

#[test]
fn testWriteMissingResource() {
    let handler = StreamHandler::with_options(None, StreamHandlerOptions::default()).unwrap();
    assert_eq!(
        handler.handle(record()).unwrap_err().class,
        "LogicException"
    );
}

#[test]
fn testWriteInvalidResource() {
    let handler = StreamHandler::new("bogus://url").unwrap();
    let record = Record {
        context: array([("foo", "bar".into())]),
        extra: value::PhpArray::list([1_i64.into(), 2_i64.into(), 3_i64.into()]),
        ..Record::default()
    }
    .build();
    let error = handler.handle(record).unwrap_err();
    assert_eq!(
        (
            "UnexpectedValueException",
            "The stream or file \"bogus://url\" could not be opened in append mode: Failed to open stream: No such file or directory\nThe exception occurred while attempting to log: test\nContext: {\"foo\":\"bar\"}\nExtra: [1,2,3]".to_owned()
        ),
        (error.class.as_str(), error.message.to_string_lossy().into_owned())
    );
}

#[test]
fn testWriteNonExistingResource() {
    let handler = StreamHandler::new("ftp://foo/bar/baz/1234").unwrap();
    assert_eq!(
        handler.handle(record()).unwrap_err().class,
        "UnexpectedValueException"
    );
}

#[test]
fn testWriteNonExistingPath() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bar/1234/5678");
    let handler = StreamHandler::new(path.to_string_lossy().into_owned()).unwrap();
    handler.handle(record()).unwrap();
}

#[test]
fn testWriteNonExistingFileResource() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bar/1234/5678");
    let handler = StreamHandler::new(format!("file://{}", path.to_string_lossy())).unwrap();
    handler.handle(record()).unwrap();
}

#[cfg(unix)]
#[rstest]
#[case::path("/foo/bar/1234/5678")]
#[case::file_url("file:///foo/bar/1234/5678")]
fn testWriteNonExistingAndNotCreatablePath(#[case] path: &str) {
    // PHPUnit skips this where permissions are not checked; root may
    // create /foo.
    if is_root() {
        return;
    }
    let handler = StreamHandler::new(path).unwrap();
    let error = handler.handle(record()).unwrap_err();
    assert!(
        error.class == "UnexpectedValueException"
            && error
                .message
                .to_string_lossy()
                .starts_with("There is no existing directory at")
    );
}

/// Whether the tests run as root (uid 0), who can create `/foo`.
#[cfg(unix)]
fn is_root() -> bool {
    fs::read_to_string("/proc/self/status").map_or_else(
        |_| env::var("USER").as_deref() == Ok("root"),
        |status| {
            status
                .lines()
                .find_map(|line| line.strip_prefix("Uid:"))
                .and_then(|uids| uids.split_whitespace().next())
                == Some("0")
        },
    )
}

#[rstest]
#[case::one_m("1M", 1024 * 1024 / 10)]
#[case::ten_m("10M", 1024 * 1024)]
#[case::m1024("1024M", 1024 * 1024 * 1024 / 10)]
#[case::one_g("1G", 1024 * 1024 * 1024 / 10)]
#[case::m2000("2000M", 2000 * 1024 * 1024 / 10)]
#[case::m2050("2050M", 2050 * 1024 * 1024 / 10)]
#[case::m2048("2048M", 2048 * 1024 * 1024 / 10)]
#[case::three_g("3G", 3 * 1024 * 1024 * 1024 / 10)]
#[case::m2560("2560M", 2560 * 1024 * 1024 / 10)]
fn testPreventOOMError(#[case] php_memory: &str, #[case] expected_chunk_size: i64) {
    let stream = stream::tmpfile().unwrap();
    let handler = StreamHandler::with_options(
        Some(Stream::Resource(stream)),
        StreamHandlerOptions {
            memory_limit: Some(php_memory.to_owned()),
            ..StreamHandlerOptions::default()
        },
    )
    .unwrap();
    assert_eq!(expected_chunk_size, handler.get_stream_chunk_size());
}

#[test]
fn testSimpleOOMPrevention() {
    let stream = stream::tmpfile().unwrap();
    StreamHandler::with_options(
        Some(Stream::Resource(stream)),
        StreamHandlerOptions {
            level: LevelSpec::Level(Level::Debug),
            memory_limit: Some("2048M".to_owned()),
            ..StreamHandlerOptions::default()
        },
    )
    .unwrap();
}

#[cfg(unix)]
#[test]
fn testReopensFileIfInodeChanges() {
    let dir = tempfile::tempdir().unwrap();
    let filename = dir.path().join("test.log");
    let handler = StreamHandler::new(filename.to_string_lossy().into_owned()).unwrap();
    handler.set_formatter(Arc::new(IdentityFormatter)).unwrap();
    handler.handle(get_record(Level::Warning, "test1")).unwrap();
    fs::remove_file(&filename).unwrap();
    handler.handle(get_record(Level::Warning, "test2")).unwrap();
    assert_eq!("test2", fs::read_to_string(&filename).unwrap());
}

/// `fwrite()`'s warning that the mocked `streamWrite()` raises.
const BROKEN_PIPE: &str = "fwrite(): Write of 378 bytes failed with errno=32 Broken pipe";

/// A handler on `file://{temp}/bar/{n}/{n}` whose `streamWrite()` is
/// mocked: it keeps each stream it gets and raises the broken pipe
/// warning on the calls that `fails` picks (by count, from 1).
fn mocked_stream_write(
    dir: &tempfile::TempDir,
    fails: fn(usize) -> bool,
) -> (StreamHandler, Arc<Mutex<Vec<Resource>>>) {
    let url = format!("file://{}/bar/4242/2424", dir.path().display());
    let handler = StreamHandler::new(url).unwrap();
    let refs: Arc<Mutex<Vec<Resource>>> = Arc::default();
    let seen = refs.clone();
    let write: StreamWrite = Arc::new(move |stream: &Resource, _record| {
        let mut seen = seen.lock().unwrap();
        seen.push(stream.clone());
        fails(seen.len()).then(|| BROKEN_PIPE.to_owned())
    });
    handler.set_stream_write(Some(write));
    (handler, refs)
}

#[rstest]
fn testWriteErrorDuringWriteRetriesButThrowsIfStillFails() {
    let dir = tempfile::tempdir().unwrap();
    let (handler, refs) = mocked_stream_write(&dir, |_| true);
    let error = handler.handle(record()).unwrap_err();
    let refs = refs.lock().unwrap();
    assert_eq!(
        (
            error.class.as_str(),
            error.message.to_string_lossy().into_owned(),
            refs.len(),
            refs[0].same(&refs[1]),
        ),
        (
            "UnexpectedValueException",
            "Writing to the log file failed: Write of 378 bytes failed with errno=32 Broken pipe\nThe exception occurred while attempting to log: test".to_owned(),
            2,
            false,
        )
    );
}

#[rstest]
fn testWriteErrorDuringWriteRetriesWithClose() {
    let dir = tempfile::tempdir().unwrap();
    let (handler, refs) = mocked_stream_write(&dir, |count| count == 1);
    handler.handle(record()).unwrap();
    let refs = refs.lock().unwrap();
    assert_eq!(
        (
            refs.len(),
            refs[0].same(&refs[1]),
            refs[0].is_open(),
            refs[1].is_open()
        ),
        (2, false, false, true)
    );
}
