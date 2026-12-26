//! Storage/Test.php at php-console/php-console 3.1.8: the tests that
//! `FileTest` and `SessionTest` share, one case per storage.
//!
//! Upstream: php-console/php-console test/Test/Storage/Test.php

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::PhpString;
use php2rs_php_console_php_console::CliEnvironment;
use php2rs_php_console_php_console::storage::{File, Session, SharedStorage};
use rstest::rstest;
use tempfile::TempDir;

use crate::support::FakeEnvironment;

/// `initStorage()` of `FileTest` and `SessionTest`; the directory keeps the
/// file alive.
fn init_storage(kind: &str) -> (SharedStorage, Option<TempDir>) {
    match kind {
        "file" => {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("file_storage_test.data");
            let storage =
                File::new(path.to_str().unwrap(), false, &CliEnvironment::default()).unwrap();
            (Arc::new(storage), Some(dir))
        }
        _ => (
            Arc::new(Session::new(
                "__PHP_Console_postponed",
                Arc::new(FakeEnvironment::default()),
            )),
            None,
        ),
    }
}

/// `generateKey()`: `mt_rand() . mt_rand() . mt_rand()`.
fn generate_key() -> String {
    let mut bytes = [0_u8; 12];
    getrandom::fill(&mut bytes).unwrap();
    bytes
        .chunks(4)
        .map(|chunk| (u32::from_le_bytes(chunk.try_into().unwrap()) & 0x7fff_ffff).to_string())
        .collect()
}

#[rstest]
#[case::file("file")]
#[case::session("session")]
fn testPush(#[case] kind: &str) {
    let (storage, _dir) = init_storage(kind);
    let key = generate_key();
    let data = generate_key();
    storage.push(&key, data.as_bytes()).unwrap();
    assert_eq!(
        storage.pop(&key).unwrap(),
        Some(PhpString::from(data.as_str()))
    );
}

#[rstest]
#[case::file("file")]
#[case::session("session")]
fn testPop(#[case] kind: &str) {
    let (storage, _dir) = init_storage(kind);
    let key = generate_key();
    let data = generate_key();
    storage.push(&key, data.as_bytes()).unwrap();
    storage.pop(&key).unwrap();
    assert_eq!(storage.pop(&key).unwrap(), None);
}

#[rstest]
#[case::file("file")]
#[case::session("session")]
fn testSetKeyLifetime(#[case] kind: &str) {
    let (storage, _dir) = init_storage(kind);
    let key = generate_key();
    storage.set_key_lifetime(1);
    storage.push(&key, b"123").unwrap();
    thread::sleep(Duration::from_secs(2));
    storage.push(&generate_key(), b"123").unwrap();
    assert_eq!(storage.pop(&key).unwrap(), None);
}
