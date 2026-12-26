//! PHP's pcntl signal functions, which `SignalHandler` uses:
//! `pcntl_signal()`, `pcntl_signal_get_handler()`,
//! `pcntl_signal_dispatch()`, `pcntl_async_signals()` and
//! `posix_kill(posix_getpid(), $signo)`.
//!
//! The signals are caught with the `signal-hook` crate, which installs the
//! process's signal handlers without `unsafe` code in this crate. As in
//! PHP, a caught signal waits until [`signal_dispatch`] runs its handler;
//! with asynchronous signals on, a background thread runs it as soon as
//! the signal arrives (PHP runs it in the main thread at the next
//! instruction). The handlers and settings are process-wide, as signals
//! are.
//!
//! Differences from PHP: `signal-hook` installs every handler with
//! `SA_RESTART`, so `$restart_syscalls` is kept but has no effect; the
//! handlers get no `$siginfo`; `SIGKILL`, `SIGSTOP`, `SIGILL`, `SIGFPE`
//! and `SIGSEGV` cannot be caught (`signal()` answers `false`); and a
//! caught signal whose handler is `SIG_DFL` gets the default action
//! through `signal_hook::low_level::emulate_default_handler()`.
//!
//! These belong in php2rs-compatibility-tools; they live here until it has them.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a signal handler is shared by the handler table, its callers and the dispatch thread"
)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::{fmt, thread};

use php2rs_compatibility_tools::value::PhpArray;
use signal_hook::consts::FORBIDDEN;
use signal_hook::iterator::{Handle, Signals};
use signal_hook::low_level;

/// A signal handler: `fn(int $signo, ?array $siginfo)`.
pub type SignalCallback = Arc<dyn Fn(i32, Option<&PhpArray>) + Send + Sync>;

/// What `pcntl_signal()` sets for a signal.
#[derive(Clone)]
pub enum SignalAction {
    /// `SIG_DFL`.
    Default,
    /// `SIG_IGN`.
    Ignore,
    /// A callable.
    Handler(SignalCallback),
}

impl fmt::Debug for SignalAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Default => "SIG_DFL",
            Self::Ignore => "SIG_IGN",
            Self::Handler(_) => "Handler",
        })
    }
}

/// The signals caught so far, the handlers, and the asynchronous mode.
struct State {
    actions: BTreeMap<i32, SignalAction>,
    restart_syscalls: BTreeMap<i32, bool>,
    /// Caught signals that wait for `pcntl_signal_dispatch()`.
    signals: Option<Signals>,
    /// The background thread's signals, while signals are asynchronous.
    async_handle: Option<Handle>,
}

static STATE: Mutex<State> = Mutex::new(State {
    actions: BTreeMap::new(),
    restart_syscalls: BTreeMap::new(),
    signals: None,
    async_handle: None,
});

#[expect(
    clippy::expect_used,
    reason = "guide #handling-poison: a poisoned lock propagates the other thread's panic"
)]
fn state() -> MutexGuard<'static, State> {
    STATE
        .lock()
        .expect("a thread panicked while it held the pcntl lock")
}

/// `pcntl_signal($signal, $handler, $restart_syscalls)`.
pub fn signal(signo: i32, action: SignalAction, restart_syscalls: bool) -> bool {
    if FORBIDDEN.contains(&signo) || signo <= 0 {
        return false;
    }
    let mut state = state();
    if state.signals.is_none() {
        match Signals::new::<[i32; 0], i32>([]) {
            Ok(signals) => state.signals = Some(signals),
            Err(_) => return false,
        }
    }
    let added = state
        .signals
        .as_ref()
        .is_some_and(|signals| signals.add_signal(signo).is_ok());
    if !added {
        return false;
    }
    if let Some(handle) = &state.async_handle
        && handle.add_signal(signo).is_err()
    {
        return false;
    }
    state.actions.insert(signo, action);
    state.restart_syscalls.insert(signo, restart_syscalls);
    drop(state);
    true
}

/// `pcntl_signal_get_handler($signal)`: `SIG_DFL` for a signal that has
/// no handler.
pub fn signal_get_handler(signo: i32) -> SignalAction {
    state()
        .actions
        .get(&signo)
        .cloned()
        .unwrap_or(SignalAction::Default)
}

/// Runs the handler of a caught signal.
fn run(signo: i32) {
    match signal_get_handler(signo) {
        SignalAction::Default => {
            let _ = low_level::emulate_default_handler(signo);
        }
        SignalAction::Ignore => {}
        SignalAction::Handler(handler) => handler(signo, None),
    }
}

/// `pcntl_signal_dispatch()`: runs the handlers of the signals caught
/// since the last call. With asynchronous signals on, the background
/// thread has run them already.
pub fn signal_dispatch() -> bool {
    let mut state = state();
    let is_async = state.async_handle.is_some();
    let pending: Vec<i32> = state
        .signals
        .as_mut()
        .map_or_else(Vec::new, |signals| signals.pending().collect());
    drop(state);
    if !is_async {
        for signo in pending {
            run(signo);
        }
    }
    true
}

/// `pcntl_async_signals($enable)`: the old setting; `None` only reads it.
pub fn async_signals(enable: Option<bool>) -> bool {
    let mut state = state();
    let old = state.async_handle.is_some();
    match enable {
        Some(true) if !old => {
            let caught: Vec<i32> = state.actions.keys().copied().collect();
            let Ok(mut signals) = Signals::new(&caught) else {
                return old;
            };
            // Signals caught so far stay for pcntl_signal_dispatch().
            let pending: Vec<i32> = state
                .signals
                .as_mut()
                .map_or_else(Vec::new, |signals| signals.pending().collect());
            state.async_handle = Some(signals.handle());
            drop(state);
            for signo in pending {
                run(signo);
            }
            thread::spawn(move || {
                for signo in signals.forever() {
                    run(signo);
                }
            });
        }
        Some(false) if old => {
            if let Some(handle) = state.async_handle.take() {
                handle.close();
            }
            // The background thread has taken these.
            if let Some(signals) = state.signals.as_mut() {
                let _ = signals.pending().count();
            }
        }
        _ => {}
    }
    old
}

/// `posix_kill(posix_getpid(), $signo)`: sends the signal to this
/// process (to the calling thread, as `raise()` does).
pub fn kill_self(signo: i32) -> bool {
    low_level::raise(signo).is_ok()
}

/// The PHP name of a signal: the last `SIG*` constant of pcntl with its
/// number, as `SignalHandler::handleSignal()` reads them.
#[cfg(target_os = "linux")]
pub const fn signal_name(signo: i32) -> Option<&'static str> {
    // Recorded from PHP 8.4.27's pcntl on Linux
    // (`tests/data/pcntl_signals.json`).
    Some(match signo {
        1 => "SIGHUP",
        2 => "SIGINT",
        3 => "SIGQUIT",
        4 => "SIGILL",
        5 => "SIGTRAP",
        6 => "SIGIOT",
        7 => "SIGBUS",
        8 => "SIGFPE",
        9 => "SIGKILL",
        10 => "SIGUSR1",
        11 => "SIGSEGV",
        12 => "SIGUSR2",
        13 => "SIGPIPE",
        14 => "SIGALRM",
        15 => "SIGTERM",
        16 => "SIGSTKFLT",
        17 => "SIGCHLD",
        18 => "SIGCONT",
        19 => "SIGSTOP",
        20 => "SIGTSTP",
        21 => "SIGTTIN",
        22 => "SIGTTOU",
        23 => "SIGURG",
        24 => "SIGXCPU",
        25 => "SIGXFSZ",
        26 => "SIGVTALRM",
        27 => "SIGPROF",
        28 => "SIGWINCH",
        29 => "SIGIO",
        30 => "SIGPWR",
        31 => "SIGBABY",
        34 => "SIGRTMIN",
        64 => "SIGRTMAX",
        _ => return None,
    })
}

/// The PHP name of a signal: on other systems, the name `signal-hook`
/// knows.
#[cfg(not(target_os = "linux"))]
pub fn signal_name(signo: i32) -> Option<&'static str> {
    low_level::signal_name(signo)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use php2rs_compatibility_tools::value::{Key, Value, json};

    use super::signal_name;

    #[test]
    fn matches_the_recorded_names() {
        let data = include_str!("../tests/data/pcntl_signals.json");
        let Ok(Value::Array(recorded)) = json::decode_assoc(data.as_bytes(), 512, false) else {
            panic!("tests/data/pcntl_signals.json is not a JSON object");
        };
        let actual: Vec<(Key, Option<&str>)> = recorded
            .keys()
            .map(|key| {
                let signo = match key {
                    Key::Int(signo) => i32::try_from(*signo).unwrap_or_default(),
                    Key::Str(_) => 0,
                };
                (key.clone(), signal_name(signo))
            })
            .collect();
        let expected: Vec<(Key, Option<&str>)> = recorded
            .iter()
            .map(|(key, name)| {
                (
                    key.clone(),
                    match name {
                        Value::String(name) => name.to_str(),
                        _ => None,
                    },
                )
            })
            .collect();
        assert_eq!(actual, expected);
    }
}
