//! ProcessHandlerTest.php at monolog/monolog e371dd28.
//!
//! `DUMMY_COMMAND` is `php -r "echo fgets(STDIN);"`; here `head -n 1`
//! does the same without PHP. The tests that need a running command are
//! for Unix shells. `testWriteOpensProcessAndWritesToStdInOfProcess`
//! mocks `writeProcessInput()`; here the command writes its standard
//! input to a file, which the test reads.
//!
//! Not ported: the `TypeError` data sets (Rust's types reject them at
//! compile time), and the two tests that mock the protected
//! `selectErrorStream()` and `readProcessErrors()`.
//!
//! Upstream: monolog/monolog tests/Monolog/Handler/ProcessHandlerTest.php

use std::{env, fs};

use php2rs_seldaek_monolog::Level;
use php2rs_seldaek_monolog::handler::{HandlerInterface, ProcessHandler};

use crate::support::get_record;

/// `DUMMY_COMMAND`.
const DUMMY_COMMAND: &str = "head -n 1";

fn handler(command: &str) -> ProcessHandler {
    ProcessHandler::new(command, Level::Debug, true, None, 1.0).unwrap()
}

#[cfg(unix)]
#[test]
fn testWriteOpensProcessAndWritesToStdInOfProcess() {
    let fixtures = ["chuck norris", "foobar1337"];
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("input");
    let handler = handler(&format!("cat > '{}'", file.display()));
    handler
        .handle(get_record(Level::Warning, fixtures[0]))
        .unwrap();
    handler
        .handle(get_record(Level::Error, fixtures[1]))
        .unwrap();
    handler.close().unwrap();
    let input = fs::read_to_string(&file).unwrap();
    assert_eq!(
        (true, true),
        (input.contains(fixtures[0]), input.contains(fixtures[1]))
    );
}

#[test]
fn testConstructWithInvalidCommandThrowsInvalidArgumentException() {
    let thrown = ProcessHandler::new("", Level::Debug, true, None, 1.0).unwrap_err();
    assert_eq!("InvalidArgumentException", thrown.class);
}

#[test]
fn testConstructWithInvalidCwdThrowsInvalidArgumentException() {
    let thrown = ProcessHandler::new(DUMMY_COMMAND, Level::Debug, true, Some(""), 1.0).unwrap_err();
    assert_eq!("InvalidArgumentException", thrown.class);
}

#[test]
fn testConstructWithValidCwdWorks() {
    let temp = env::temp_dir();
    let handler = ProcessHandler::new(
        DUMMY_COMMAND,
        Level::Debug,
        true,
        Some(&temp.display().to_string()),
        1.0,
    );
    assert!(
        handler.is_ok(),
        "Constructed handler is not a ProcessHandler."
    );
}

#[cfg(unix)]
#[test]
fn testStartupWithErrorsThrowsUnexpectedValueException() {
    let handler = handler(">&2 echo \"some fake error message\"");
    let thrown = handler
        .handle(get_record(Level::Warning, "some warning in the house"))
        .unwrap_err();
    assert_eq!("UnexpectedValueException", thrown.class);
}

#[cfg(unix)]
#[test]
fn testCloseClosesProcess() {
    let handler = handler(DUMMY_COMMAND);
    handler
        .handle(get_record(Level::Warning, "21 is only the half truth"))
        .unwrap();
    let running = handler.has_process();
    handler.close().unwrap();
    assert_eq!(
        (true, false),
        (running, handler.has_process()),
        "Process is not running although it should, or still running although it should not."
    );
}
