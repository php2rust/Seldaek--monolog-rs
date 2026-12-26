//! MercurialProcessorTest.php at monolog/monolog 3.14.0.
//!
//! Upstream: monolog/monolog tests/Monolog/Processor/MercurialProcessorTest.php
//!
//! PHP's test changes the working directory to a new repository. Rust
//! tests share the process and its working directory, and the processor
//! reads Mercurial once per process, so the test runs this test binary
//! again as a child in the repository, which writes what it found to a
//! file.

use std::path::Path;
use std::process::Command;
use std::{env, fs};

use php2rs_compatibility_tools::value::Value;
use php2rs_seldaek_monolog::processor::{MercurialProcessor, ProcessorInterface};
use rstest::rstest;

use crate::support::record;

/// Names the file the child writes to; the child runs only when it is set.
const CHILD: &str = "MONOLOG_MERCURIAL_CHILD";

/// `exec($command)` in `dir`.
fn exec(dir: &Path, command: &[&str]) {
    let _ = Command::new(command[0])
        .args(&command[1..])
        .current_dir(dir)
        .output();
}

/// The child of testProcessor: does nothing unless the test runs it.
#[rstest]
fn mercurial_child_process() {
    let Ok(path) = env::var(CHILD) else {
        return;
    };
    let processor = MercurialProcessor::default();
    let record = processor.process(record()).unwrap();
    let hg = record.extra.get(&"hg".into()).and_then(Value::as_array);
    let field = |key: &str| {
        hg.and_then(|hg| hg.get(&key.into()))
            .and_then(Value::to_php_string)
            .map_or_default(|value| value.to_string_lossy().into_owned())
    };
    let found = format!(
        "{}\n{}\n{}",
        hg.is_some(),
        field("branch"),
        field("revision")
    );
    fs::write(path, found).unwrap();
}

#[rstest]
fn testProcessor() {
    let has_hg = Command::new("hg")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !has_hg {
        // markTestSkipped('hg is missing')
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let test_dir = dir.path().join("monolog-processor-mercurial-test");
    fs::create_dir_all(&test_dir).unwrap();

    exec(&test_dir, &["hg", "init"]);
    exec(&test_dir, &["hg", "branch", "default"]);
    fs::write(test_dir.join("test.txt"), b"").unwrap();
    exec(&test_dir, &["hg", "add", "test.txt"]);
    exec(
        &test_dir,
        &["hg", "commit", "-u", "foo", "-m", "initial commit"],
    );

    let found = dir.path().join("found");
    let output = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "processor::mercurial_processor_test::mercurial_child_process",
            "--test-threads=1",
            "--quiet",
        ])
        .current_dir(&test_dir)
        .env(CHILD, &found)
        .output()
        .unwrap();
    assert_eq!(
        (
            output.status.success(),
            fs::read_to_string(&found).unwrap_or_default()
        ),
        (true, "true\ndefault\n0".to_owned())
    );
}
