//! `SignalHandler`: logs the signals the process receives.
//!
//! On Unix, signals are caught through [`crate::pcntl`] (on the
//! `signal-hook` crate), PHP's pcntl extension. Elsewhere there is no
//! pcntl, and `registerSignalHandler()` does nothing, as in PHP without
//! the extension.
//!
//! Upstream: monolog/monolog src/Monolog/SignalHandler.php

#![expect(
    clippy::disallowed_types,
    reason = "the handler is shared by its caller and the signal handler table, as PHP shares the object"
)]

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use php2rs_compatibility_tools::value::{PhpArray, Thrown};
use php2rs_php_fig_log::{ContextValue, LogLevel};
#[cfg(unix)]
use signal_hook::low_level;

use crate::LevelSpec;
#[cfg(unix)]
use crate::Logger;
use crate::error_handler::ErrorLogger;
#[cfg(unix)]
use crate::pcntl::{self, SignalAction};
use crate::shared::lock;

/// `$previousSignalHandler[$signo]`.
#[derive(Clone)]
enum Previous {
    #[cfg(unix)]
    Action(SignalAction),
    #[cfg(not(unix))]
    #[expect(dead_code, reason = "without pcntl nothing is registered")]
    None,
}

#[derive(Default)]
struct State {
    previous_signal_handler: BTreeMap<i32, Previous>,
    signal_level_map: BTreeMap<i32, LogLevel>,
    signal_restart_syscalls: BTreeMap<i32, bool>,
}

struct Inner {
    logger: ErrorLogger,
    state: Mutex<State>,
}

/// `SignalHandler`. Clones share the same handler.
#[derive(Clone)]
pub struct SignalHandler {
    inner: Arc<Inner>,
}

impl fmt::Debug for SignalHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignalHandler")
            .field("logger", &self.inner.logger)
            .finish_non_exhaustive()
    }
}

impl SignalHandler {
    /// `new SignalHandler($logger)`.
    pub fn new(logger: impl Into<ErrorLogger>) -> Self {
        Self {
            inner: Arc::new(Inner {
                logger: logger.into(),
                state: Mutex::new(State::default()),
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.inner.state)
    }

    /// `registerSignalHandler($signo, $level, $callPrevious,
    /// $restartSyscalls, $async)`: an unknown level is the error of
    /// `Logger::toMonologLevel()`.
    #[cfg(unix)]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "PHP's registerSignalHandler() signature"
    )]
    pub fn register_signal_handler(
        &self,
        signo: i32,
        level: impl Into<LevelSpec>,
        call_previous: bool,
        restart_syscalls: bool,
        async_signals: Option<bool>,
    ) -> Result<&Self, Thrown> {
        let level = Logger::to_monolog_level(level)?.to_psr_log_level();
        {
            let mut state = self.state();
            if call_previous {
                state
                    .previous_signal_handler
                    .insert(signo, Previous::Action(pcntl::signal_get_handler(signo)));
            } else {
                state.previous_signal_handler.remove(&signo);
            }
            state.signal_level_map.insert(signo, level);
            state
                .signal_restart_syscalls
                .insert(signo, restart_syscalls);
        }
        if let Some(enable) = async_signals {
            pcntl::async_signals(Some(enable));
        }
        let this = self.clone();
        pcntl::signal(
            signo,
            SignalAction::Handler(Arc::new(move |signo, siginfo| {
                this.handle_signal(signo, siginfo);
            })),
            restart_syscalls,
        );
        Ok(self)
    }

    /// `registerSignalHandler(...)` without pcntl: nothing to do.
    #[cfg(not(unix))]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "PHP's registerSignalHandler() signature"
    )]
    pub fn register_signal_handler(
        &self,
        _signo: i32,
        _level: impl Into<LevelSpec>,
        _call_previous: bool,
        _restart_syscalls: bool,
        _async_signals: Option<bool>,
    ) -> Result<&Self, Thrown> {
        Ok(self)
    }

    /// `handleSignal($signo, $siginfo)`: logs the signal, then runs the
    /// previous handler (`SIG_DFL` gets the signal's default action).
    pub fn handle_signal(&self, signo: i32, siginfo: Option<&PhpArray>) {
        let (level, previous) = {
            let state = self.state();
            (
                state
                    .signal_level_map
                    .get(&signo)
                    .copied()
                    .unwrap_or(LogLevel::Critical),
                state.previous_signal_handler.get(&signo).cloned(),
            )
        };
        let signal = signal_name(signo).map_or_else(|| signo.to_string(), str::to_owned);
        let context = siginfo.map_or_else(Vec::new, |siginfo| {
            siginfo
                .iter()
                .map(|(key, value)| {
                    (
                        String::from_utf8_lossy(&key.bytes()).into_owned(),
                        ContextValue::Value(value.clone()),
                    )
                })
                .collect()
        });
        self.inner
            .logger
            .log(level, &format!("Program received signal {signal}"), context);
        let Some(previous) = previous else {
            return;
        };
        run_previous(&previous, signo, siginfo);
    }
}

/// Runs a previous handler.
#[cfg(unix)]
fn run_previous(previous: &Previous, signo: i32, siginfo: Option<&PhpArray>) {
    match previous {
        Previous::Action(SignalAction::Default) => {
            let _ = low_level::emulate_default_handler(signo);
        }
        Previous::Action(SignalAction::Ignore) => {}
        Previous::Action(SignalAction::Handler(handler)) => handler(signo, siginfo),
    }
}

/// Runs a previous handler: without pcntl there is none.
#[cfg(not(unix))]
const fn run_previous(_previous: &Previous, _signo: i32, _siginfo: Option<&PhpArray>) {}

/// The name of a signal, from pcntl's constants.
#[cfg(unix)]
#[cfg_attr(
    target_os = "linux",
    expect(
        clippy::missing_const_for_fn,
        reason = "the name table is const only on Linux"
    )
)]
fn signal_name(signo: i32) -> Option<&'static str> {
    pcntl::signal_name(signo)
}

/// Without pcntl there are no signal constants.
#[cfg(not(unix))]
const fn signal_name(_signo: i32) -> Option<&'static str> {
    None
}
