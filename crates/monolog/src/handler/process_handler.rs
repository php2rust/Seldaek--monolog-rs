//! `ProcessHandler`: writes records to the standard input of a command.
//!
//! PHP's `proc_open()` runs the command with `/bin/sh -c` (`cmd /C` on
//! Windows), with three pipes made non-blocking. Here a thread reads the
//! command's standard error into a buffer: `selectErrorStream()` waits for
//! data or the end of the stream for at most the timeout, and
//! `readProcessErrors()` takes what the buffer holds. The command's
//! standard output, which PHP pipes but never reads, is discarded.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/ProcessHandler.php

use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
#[expect(
    clippy::disallowed_types,
    reason = "the reader thread and the handler share the error buffer"
)]
use std::sync::Arc;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use std::{fmt, mem, thread};

use php2rs_compatibility_tools::value::{Thrown, ops};

use super::AbstractHandler;
use super::abstract_processing_handler::{AbstractProcessingHandler, processing_handler};
use crate::shared::lock;
use crate::{LevelSpec, LogRecord};

/// What the reader thread has read from the standard error.
#[derive(Debug, Default)]
struct ErrorPipe {
    data: Vec<u8>,
    closed: bool,
}

/// The error buffer and its "readable" signal.
#[derive(Debug, Default)]
struct ErrorStream {
    pipe: Mutex<ErrorPipe>,
    readable: Condvar,
}

/// A running command: its standard input and its standard error.
struct Process {
    child: Child,
    stdin: Option<ChildStdin>,
    #[expect(
        clippy::disallowed_types,
        reason = "the reader thread and the handler share the error buffer"
    )]
    errors: Arc<ErrorStream>,
}

impl fmt::Debug for Process {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Process")
            .field("id", &self.child.id())
            .finish_non_exhaustive()
    }
}

/// `ProcessHandler`: starts the command on the first record, then writes
/// each formatted record to its standard input.
#[derive(Debug)]
pub struct ProcessHandler {
    base: AbstractHandler,
    command: String,
    cwd: Option<String>,
    timeout: f64,
    process: Mutex<Option<Process>>,
}

#[expect(
    clippy::disallowed_types,
    reason = "the reader thread and the handler share the error buffer"
)]
impl ProcessHandler {
    /// `new ProcessHandler($command, $level, $bubble, $cwd, $timeout)`.
    ///
    /// An `InvalidArgumentException` for an empty command or an empty
    /// working directory.
    pub fn new(
        command: &str,
        level: impl Into<LevelSpec>,
        bubble: bool,
        cwd: Option<&str>,
        timeout: f64,
    ) -> Result<Self, Thrown> {
        if command.is_empty() {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "The command argument must be a non-empty string.",
                0,
            ));
        }
        if cwd == Some("") {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "The optional CWD argument must be a non-empty string or null.",
                0,
            ));
        }
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            command: command.to_owned(),
            cwd: cwd.map(str::to_owned),
            timeout,
            process: Mutex::new(None),
        })
    }

    /// The level, bubbling, processors and formatter.
    pub const fn handler(&self) -> &AbstractHandler {
        &self.base
    }

    /// Whether the private `$process` is an open process resource.
    pub fn has_process(&self) -> bool {
        lock(&self.process).is_some()
    }

    /// `ensureProcessIsStarted()`.
    fn ensure_process_is_started(&self) -> Result<(), Thrown> {
        if self.has_process() {
            return Ok(());
        }
        self.start_process();
        self.handle_startup_errors()
    }

    /// `startProcess()`: `proc_open()`. A command that cannot be started
    /// leaves no process, as `proc_open()`'s `false` does.
    fn start_process(&self) {
        let mut command = if cfg!(windows) {
            let mut command = Command::new("cmd");
            command.arg("/C").arg(&self.command);
            command
        } else {
            let mut command = Command::new("/bin/sh");
            command.arg("-c").arg(&self.command);
            command
        };
        if let Some(cwd) = &self.cwd {
            command.current_dir(cwd);
        }
        let Ok(mut child) = command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
        else {
            return;
        };
        let errors = Arc::new(ErrorStream::default());
        if let Some(mut stderr) = child.stderr.take() {
            let errors = Arc::clone(&errors);
            thread::spawn(move || {
                let mut buffer = [0_u8; 8192];
                loop {
                    let read = stderr.read(&mut buffer).unwrap_or(0);
                    let mut pipe = lock(&errors.pipe);
                    if read == 0 {
                        pipe.closed = true;
                    } else {
                        pipe.data.extend_from_slice(&buffer[..read]);
                    }
                    let closed = pipe.closed;
                    drop(pipe);
                    errors.readable.notify_all();
                    if closed {
                        break;
                    }
                }
            });
        }
        let stdin = child.stdin.take();
        *lock(&self.process) = Some(Process {
            child,
            stdin,
            errors,
        });
    }

    /// `handleStartupErrors()`.
    fn handle_startup_errors(&self) -> Result<(), Thrown> {
        self.select_error_stream();
        let errors = self.read_process_errors();
        if !self.has_process() || !errors.is_empty() {
            return Err(Thrown::new(
                "UnexpectedValueException",
                format!(
                    "The process \"{}\" could not be opened: {errors}",
                    self.command
                ),
                0,
            ));
        }
        Ok(())
    }

    /// `selectErrorStream()`: waits until the standard error can be read
    /// (data or its end), for at most the timeout.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the condition variable waits with the lock"
    )]
    fn select_error_stream(&self) {
        let errors: Option<Arc<ErrorStream>> = lock(&self.process)
            .as_ref()
            .map(|process| Arc::clone(&process.errors));
        let Some(errors) = errors else {
            return;
        };
        let deadline = Instant::now() + Duration::from_secs_f64(self.timeout.max(0.0));
        let mut pipe = lock(&errors.pipe);
        while pipe.data.is_empty() && !pipe.closed {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            pipe = match errors.readable.wait_timeout(pipe, deadline - now) {
                Ok((pipe, _)) => pipe,
                // guide #handling-poison: the reader thread panicked
                Err(_) => return,
            };
        }
    }

    /// `readProcessErrors()`: what the standard error holds now.
    fn read_process_errors(&self) -> String {
        let errors: Option<Arc<ErrorStream>> = lock(&self.process)
            .as_ref()
            .map(|process| Arc::clone(&process.errors));
        let Some(errors) = errors else {
            return String::new();
        };
        let data = mem::take(&mut lock(&errors.pipe).data);
        String::from_utf8_lossy(&data).into_owned()
    }

    /// `writeProcessInput($string)`. A failed write is ignored, as
    /// `fwrite()`'s `false` is.
    fn write_process_input(&self, string: &[u8]) {
        if let Some(stdin) = lock(&self.process)
            .as_mut()
            .and_then(|process| process.stdin.as_mut())
        {
            let _ = stdin.write_all(string);
            let _ = stdin.flush();
        }
    }

    /// `close()`: closes the pipes and waits for the command to end.
    #[expect(clippy::unnecessary_wraps, reason = "the HandlerInterface signature")]
    pub fn close(&self) -> Result<(), Thrown> {
        let process = lock(&self.process).take();
        if let Some(mut process) = process {
            drop(process.stdin.take());
            // proc_close() returns the exit code, which close() ignores.
            let _ = process.child.wait();
        }
        Ok(())
    }

    fn reset_handler(&self) {
        self.base.reset_processors();
    }
}

impl Drop for ProcessHandler {
    /// `Handler::__destruct()`: closes, and drops any error.
    fn drop(&mut self) {
        let _ = self.close();
    }
}

impl AbstractProcessingHandler for ProcessHandler {
    fn base(&self) -> &AbstractHandler {
        &self.base
    }

    fn write(&self, record: LogRecord) -> Result<(), Thrown> {
        self.ensure_process_is_started()?;
        self.write_process_input(ops::to_string(&record.formatted)?.as_bytes());
        let errors = self.read_process_errors();
        if !errors.is_empty() {
            return Err(Thrown::new(
                "UnexpectedValueException",
                format!("Errors while writing to process: {errors}"),
                0,
            ));
        }
        Ok(())
    }
}

processing_handler!(ProcessHandler, reset = reset_handler);
