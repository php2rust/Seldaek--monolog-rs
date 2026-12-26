//! Storage/FileTest.php at php-console/php-console 3.1.8. Its shared
//! storage tests are in `test.rs`.
//!
//! Upstream: php-console/php-console test/Test/Storage/FileTest.php

use std::path::MAIN_SEPARATOR;

use php2rs_compatibility_tools::value;
use php2rs_php_console_php_console::storage::File;
use tempfile::TempDir;

use crate::support::FakeEnvironment;

/// `initStorage(true)` with `$_SERVER['DOCUMENT_ROOT']`.
fn init_storage(dir: &TempDir, document_root: &str) -> Result<File, value::Thrown> {
    let file_path = dir.path().join("file_storage_test.data");
    let mut environment = FakeEnvironment::default();
    environment
        .server
        .insert("DOCUMENT_ROOT".to_owned(), document_root.to_owned());
    File::new(file_path.to_str().unwrap(), true, &environment)
}

#[test]
fn testPathUnderDocRootThrowsException() {
    let dir = tempfile::tempdir().unwrap();
    let doc_root = dir.path().canonicalize().unwrap();
    let error = init_storage(&dir, doc_root.to_str().unwrap()).unwrap_err();
    assert_eq!(error.class, "Exception");
}

#[test]
fn testPathNotUnderDocRoot() {
    let dir = tempfile::tempdir().unwrap();
    let file_path = dir
        .path()
        .canonicalize()
        .unwrap()
        .join("file_storage_test.data");
    let doc_root = format!("{}{}bla", file_path.display(), MAIN_SEPARATOR);
    assert!(init_storage(&dir, &doc_root).is_ok());
}
