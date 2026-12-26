//! SignalHandlerTest.php at monolog/monolog 3.14.0. Signals go through
//! `php2rs_seldaek_php2rs_seldaek_monolog::pcntl` (PHP's pcntl on the `signal-hook` crate). Signal
//! handlers are process-wide, so the tests that set them take a lock and
//! put the handlers and the asynchronous mode back. PHP's `pcntl_fork()`
//! child is this test binary run again for `signal_child_process`; it
//! sets the thread's signal mask with `nix`, as `pcntl_sigprocmask()`.
//! With asynchronous signals, a background thread runs the handler soon
//! after the signal, so the tests wait for it (up to two seconds).
//!
//! testRegisterSyscallRestartingSignalHandler is `n/a`: `signal-hook`
//! installs every handler with `SA_RESTART`.
//!
//! Upstream: monolog/monolog tests/Monolog/SignalHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_seldaek_monolog::handler::TestHandler;
use php2rs_seldaek_monolog::signal_handler::SignalHandler;
use php2rs_seldaek_monolog::{Level, Logger, SharedMonologLogger};
use rstest::rstest;

use crate::support::{array, test_handler};

/// `new Logger('test', [$handler = new TestHandler])`.
fn logger() -> (SharedMonologLogger, Arc<TestHandler>) {
    let handler = test_handler();
    let logger = Logger::new("test");
    logger.push_handler(handler.clone());
    (Arc::new(logger), handler)
}

#[rstest]
fn testHandleSignal() {
    let (logger, handler) = logger();
    let signal_handler = SignalHandler::new(logger);
    let signo = 2; // SIGINT.
    let siginfo = array([
        ("signo", Value::Int(i64::from(signo))),
        ("errno", Value::Int(0)),
        ("code", Value::Int(0)),
    ]);
    signal_handler.handle_signal(signo, Some(&siginfo));
    let records = handler.get_records();
    assert_eq!(
        (
            records.len(),
            handler.has_records(Level::Critical).unwrap(),
            records[0].context.clone(),
        ),
        (1, true, siginfo)
    );
}

#[cfg(unix)]
mod unix {
    use std::collections::BTreeMap;
    use std::io::Write as _;
    use std::process::Command;
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::{Duration, Instant};
    use std::{env, fs, process, thread};

    use nix::sys::signal::{SigSet, SigmaskHow, Signal, pthread_sigmask};
    use php2rs_seldaek_monolog::handler::{
        FormattableHandlerInterface as _, StreamHandler, TestHandler,
    };
    use php2rs_seldaek_monolog::pcntl::{self, SignalAction};
    use php2rs_seldaek_monolog::signal_handler::SignalHandler;
    use php2rs_seldaek_monolog::{Level, Logger};
    use rstest::{fixture, rstest};
    use signal_hook::consts::{SIGCONT, SIGINT, SIGURG};

    use super::logger;
    use crate::support::IdentityFormatter;

    /// The tests that set signal handlers.
    static SIGNALS: Mutex<()> = Mutex::new(());

    /// The environment variable that makes `signal_child_process` the
    /// forked child: `path:signo:callPrevious`.
    const CHILD: &str = "MONOLOG_SIGNAL_CHILD";

    /// `setUp()` and `tearDown()`: the signal handlers the test changed
    /// and the asynchronous mode are put back.
    struct Setup {
        _guard: MutexGuard<'static, ()>,
        async_signal_handling: bool,
        signal_handlers: BTreeMap<i32, SignalAction>,
    }

    impl Setup {
        /// `setSignalHandler($signo, $handler)`.
        fn set_signal_handler(&mut self, signo: i32, handler: SignalAction) -> bool {
            self.signal_handlers
                .entry(signo)
                .or_insert_with(|| pcntl::signal_get_handler(signo));
            pcntl::signal(signo, handler, true)
        }
    }

    impl Drop for Setup {
        fn drop(&mut self) {
            pcntl::async_signals(Some(self.async_signal_handling));
            pcntl::signal_dispatch();
            for (signo, handler) in &self.signal_handlers {
                pcntl::signal(*signo, handler.clone(), true);
            }
        }
    }

    #[fixture]
    fn setup() -> Setup {
        let guard = SIGNALS.lock().unwrap();
        Setup {
            _guard: guard,
            async_signal_handling: pcntl::async_signals(None),
            signal_handlers: BTreeMap::new(),
        }
    }

    /// Waits up to two seconds for the background thread to log `count`
    /// records.
    fn wait_for_records(handler: &TestHandler, count: usize) -> usize {
        let start = Instant::now();
        while handler.get_records().len() < count && start.elapsed() < Duration::from_secs(2) {
            thread::sleep(Duration::from_millis(5));
        }
        handler.get_records().len()
    }

    #[rstest]
    fn testRegisterSignalHandler(mut setup: Setup) {
        // SIGCONT and SIGURG should be ignored by default.
        let ignored = (
            setup.set_signal_handler(SIGCONT, SignalAction::Ignore),
            setup.set_signal_handler(SIGURG, SignalAction::Ignore),
        );

        let (logger, handler) = logger();
        let signal_handler = SignalHandler::new(logger);

        let first = (pcntl::kill_self(SIGURG), pcntl::signal_dispatch());
        let before_register = handler.get_records().len();

        signal_handler
            .register_signal_handler(SIGURG, Level::Info, false, false, Some(false))
            .unwrap();

        let second = (pcntl::kill_self(SIGCONT), pcntl::signal_dispatch());
        let after_sigcont = handler.get_records().len();

        let third = (pcntl::kill_self(SIGURG), pcntl::signal_dispatch());
        let after_sigurg = handler.get_records().len();

        assert_eq!(
            (
                ignored,
                first,
                before_register,
                second,
                after_sigcont,
                third,
                after_sigurg,
                handler.has_record_that_contains("SIGURG", Level::Info),
            ),
            (
                (true, true),
                (true, true),
                0,
                (true, true),
                0,
                (true, true),
                1,
                true
            )
        );
    }

    /// The child of testRegisterDefaultPreviousSignalHandler: does nothing
    /// unless the test runs it.
    #[test]
    fn signal_child_process() {
        let Ok(spec) = env::var(CHILD) else {
            return;
        };
        let mut parts = spec.rsplitn(3, ':');
        let call_previous = parts.next() == Some("true");
        let signo: i32 = parts.next().and_then(|signo| signo.parse().ok()).unwrap();
        let path = parts.next().unwrap().to_owned();

        let stream_handler = StreamHandler::new(path.as_str()).unwrap();
        stream_handler
            .set_formatter(Arc::new(IdentityFormatter))
            .unwrap();
        let logger = Logger::new("test");
        logger.push_handler(Arc::new(stream_handler));
        let signal_handler = SignalHandler::new(Arc::new(logger));
        signal_handler
            .register_signal_handler(signo, Level::Info, call_previous, false, Some(false))
            .unwrap();
        let mut sigcont = SigSet::empty();
        sigcont.add(Signal::SIGCONT);
        pthread_sigmask(SigmaskHow::SIG_SETMASK, Some(&sigcont), None).unwrap();
        pcntl::kill_self(signo);
        pcntl::signal_dispatch();
        // If call_previous is true, SIGINT should terminate by this line.
        let mut oldset = SigSet::empty();
        pthread_sigmask(
            SigmaskHow::SIG_SETMASK,
            Some(&SigSet::empty()),
            Some(&mut oldset),
        )
        .unwrap();
        let blocked: Vec<String> = oldset
            .iter()
            .map(|signal| (signal as i32).to_string())
            .collect();
        fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(blocked.join(" ").as_bytes())
            .unwrap();
        pcntl::kill_self(signo);
        pcntl::signal_dispatch();
        process::exit(0);
    }

    #[rstest]
    #[case::sigint(SIGINT, false, format!("Program received signal SIGINT{SIGCONT}Program received signal SIGINT"))]
    #[case::sigint_call_previous(SIGINT, true, "Program received signal SIGINT".to_owned())]
    #[case::sigurg(SIGURG, false, format!("Program received signal SIGURG{SIGCONT}Program received signal SIGURG"))]
    #[case::sigurg_call_previous(SIGURG, true, format!("Program received signal SIGURG{SIGCONT}Program received signal SIGURG"))]
    fn testRegisterDefaultPreviousSignalHandler(
        #[case] signo: i32,
        #[case] call_previous: bool,
        #[case] expected: String,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("monolog-signal");
        fs::write(&path, b"").unwrap();
        let status = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "signal_handler_test::unix::signal_child_process",
                "--test-threads=1",
                "--quiet",
            ])
            .env(CHILD, format!("{}:{signo}:{call_previous}", path.display()))
            .output()
            .unwrap();
        assert_eq!(
            (
                status.status.code().is_some() || !status.status.success(),
                fs::read_to_string(&path).unwrap()
            ),
            (true, expected)
        );
    }

    #[rstest]
    #[case::not_call_previous(false)]
    #[case::call_previous(true)]
    fn testRegisterCallablePreviousSignalHandler(mut setup: Setup, #[case] call_previous: bool) {
        setup.set_signal_handler(SIGURG, SignalAction::Ignore);

        let (logger, handler) = logger();
        let signal_handler = SignalHandler::new(logger);
        let previous_called = Arc::new(Mutex::new(0));
        let counter = previous_called.clone();
        pcntl::signal(
            SIGURG,
            SignalAction::Handler(Arc::new(move |_, _| {
                *counter.lock().unwrap() += 1;
            })),
            true,
        );
        signal_handler
            .register_signal_handler(SIGURG, Level::Info, call_previous, false, Some(false))
            .unwrap();
        let sent = (pcntl::kill_self(SIGURG), pcntl::signal_dispatch());
        let previous_calls = *previous_called.lock().unwrap();
        assert_eq!(
            (
                sent,
                handler.get_records().len(),
                handler.has_record_that_contains("SIGURG", Level::Info),
                previous_calls,
            ),
            ((true, true), 1, true, usize::from(call_previous))
        );
    }

    #[rstest]
    #[case::off_off(false, Some(false), 0, 1)]
    #[case::off_keep(false, None, 0, 1)]
    #[case::off_on(false, Some(true), 1, 1)]
    #[case::on_off(true, Some(false), 0, 1)]
    #[case::on_keep(true, None, 1, 1)]
    #[case::on_on(true, Some(true), 1, 1)]
    fn testRegisterAsyncSignalHandler(
        mut setup: Setup,
        #[case] initial_async: bool,
        #[case] desired_async: Option<bool>,
        #[case] expected_before: usize,
        #[case] expected_after: usize,
    ) {
        setup.set_signal_handler(SIGURG, SignalAction::Ignore);
        pcntl::async_signals(Some(initial_async));

        let (logger, handler) = logger();
        let signal_handler = SignalHandler::new(logger);
        signal_handler
            .register_signal_handler(SIGURG, Level::Info, false, false, desired_async)
            .unwrap();
        let sent = pcntl::kill_self(SIGURG);
        let before = if expected_before > 0 {
            wait_for_records(&handler, expected_before)
        } else {
            handler.get_records().len()
        };
        let dispatched = pcntl::signal_dispatch();
        let after = handler.get_records().len();
        assert_eq!(
            (sent, before, dispatched, after),
            (true, expected_before, true, expected_after)
        );
    }
}
