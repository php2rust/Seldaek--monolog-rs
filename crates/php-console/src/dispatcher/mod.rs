//! `PhpConsole\Dispatcher`: the base of the dispatchers, which send
//! messages through a connector, and its trace formatting.
//!
//! PHP's dispatchers read `debug_backtrace()`. Rust code has no PHP call
//! stack, so a dispatcher reads its backtrace from a [`Backtrace`]
//! function, which gives none unless one is set.
//!
//! Upstream: php-console/php-console src/PhpConsole/Dispatcher.php

mod debug;
mod errors;

use std::fmt;
use std::sync::{Mutex, Weak};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

pub use self::debug::Debug;
pub use self::errors::Errors;
use crate::connector::{Connector, Message, SharedDumper, TraceCall, lock};
use crate::php::{len, substr_start, text, var_export};

/// `debug_backtrace()`: the calls, innermost first, as PHP's frame
/// arrays (`file`, `line`, `function`, `class`, `type`, `args`).
pub type Backtrace = Box<dyn Fn() -> Vec<PhpArray> + Send + Sync>;

/// `$ignoreTraceCalls`: which calls to leave out of a trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IgnoreTraceCalls {
    /// A number of innermost calls.
    Number(i64),
    /// Calls of classes whose names contain one of these prefixes, and of
    /// `PhpConsole` itself.
    ClassPrefixes(Vec<String>),
    /// `null`: no trace at all.
    NoTrace,
}

impl Default for IgnoreTraceCalls {
    fn default() -> Self {
        Self::Number(0)
    }
}

/// The parts of `Dispatcher` that both dispatchers have.
pub(crate) struct Base {
    connector: Weak<Connector>,
    dumper: Mutex<SharedDumper>,
    backtrace: Mutex<Option<Backtrace>>,
}

impl fmt::Debug for Base {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dispatcher").finish_non_exhaustive()
    }
}

impl Base {
    /// `new Dispatcher($connector, $dumper)`.
    pub(crate) fn new(connector: Weak<Connector>, dumper: SharedDumper) -> Self {
        Self {
            connector,
            dumper: Mutex::new(dumper),
            backtrace: Mutex::new(None),
        }
    }

    /// `setDumper($dumper)`.
    pub(crate) fn set_dumper(&self, dumper: SharedDumper) {
        *lock(&self.dumper) = dumper;
    }

    /// `$this->dumper->dump($var)`.
    pub(crate) fn dump(&self, var: &Value) -> Value {
        let dumper = lock(&self.dumper).clone();
        let dumper = lock(&dumper);
        dumper.dump(var)
    }

    /// Sets the function that stands for `debug_backtrace()`.
    pub(crate) fn set_backtrace(&self, backtrace: Backtrace) {
        *lock(&self.backtrace) = Some(backtrace);
    }

    /// `debug_backtrace()`.
    pub(crate) fn backtrace(&self) -> Vec<PhpArray> {
        lock(&self.backtrace)
            .as_ref()
            .map_or_else(Vec::new, |backtrace| backtrace())
    }

    /// `isActive()`.
    pub(crate) fn is_active(&self) -> bool {
        self.connector
            .upgrade()
            .is_some_and(|connector| connector.is_active_client())
    }

    /// `sendMessage($message)`.
    pub(crate) fn send_message(&self, message: Message) {
        if let Some(connector) = self.connector.upgrade() {
            connector.send_message(message);
        }
    }
}

/// `fetchTrace($trace, $file, $line, $ignoreTraceCalls)`: the calls of
/// `trace`, outermost first, without the ignored ones. The first kept
/// call with a file sets `file` and `line` when they are not set.
pub fn fetch_trace(
    trace: &[PhpArray],
    file: &mut Option<String>,
    line: &mut Option<i64>,
    ignore_trace_calls: &IgnoreTraceCalls,
) -> Vec<TraceCall> {
    let ignore_by_number = match ignore_trace_calls {
        IgnoreTraceCalls::Number(number) => *number,
        _ => 0,
    };
    let ignore_by_class_prefixes = match ignore_trace_calls {
        IgnoreTraceCalls::ClassPrefixes(prefixes) => {
            let mut prefixes = prefixes.clone();
            prefixes.push("PhpConsole".to_owned());
            Some(prefixes)
        }
        _ => None,
    };
    let mut kept = Vec::new();
    for (i, call) in trace.iter().enumerate() {
        let i = len(i);
        let call_file = string(call, "file");
        let call_line = call.get(&Key::from("line")).cloned().unwrap_or_default();
        if file.as_deref().is_none_or(str::is_empty)
            && *ignore_trace_calls == IgnoreTraceCalls::Number(i)
            && let Some(call_file) = &call_file
        {
            *file = Some(call_file.clone());
            *line = match call_line {
                Value::Int(number) => Some(number),
                _ => None,
            };
        }
        let mut ignored = match (&ignore_by_class_prefixes, string(call, "class")) {
            (Some(prefixes), Some(class)) => prefixes
                .iter()
                .any(|prefix| class.contains(prefix.as_str())),
            _ => false,
        };
        let same_source = call_file.is_some()
            && call_file == *file
            && loose_equals(&call_line, &line.map_or(Value::Null, Value::Int));
        if i < ignore_by_number || same_source {
            ignored = true;
        }
        if !ignored {
            kept.push(call);
        }
    }
    kept.iter()
        .rev()
        .map(|call| {
            let mut args = Vec::new();
            if let Some(Value::Array(call_args)) = call.get(&Key::from("args")) {
                for arg in call_args.values() {
                    args.push(match arg {
                        Value::Object(object) => object.class().to_owned(),
                        Value::Array(array) => format!("Array[{}]", array.len()),
                        _ => {
                            let exported = var_export(arg);
                            if exported.len() > 15 {
                                let mut cut = substr_start(&exported, 15);
                                cut.extend_from_slice(b"...'");
                                String::from_utf8_lossy(&cut).into_owned()
                            } else {
                                String::from_utf8_lossy(&exported).into_owned()
                            }
                        }
                    });
                }
            }
            let mut function = string(call, "function").unwrap_or_default();
            if function
                .find("{closure}")
                .is_some_and(|position| position > 0)
            {
                "{closure}".clone_into(&mut function);
            }
            let prefix = string(call, "class").map_or_else(String::new, |class| {
                format!("{class}{}", string(call, "type").unwrap_or_default())
            });
            TraceCall {
                file: string(call, "file"),
                line: match call.get(&Key::from("line")) {
                    Some(Value::Int(number)) => Some(*number),
                    _ => None,
                },
                call: format!("{prefix}{function}({})", args.join(", ")),
            }
        })
        .collect()
}

/// A string entry of a frame.
fn string(call: &PhpArray, key: &str) -> Option<String> {
    call.get(&Key::from(key))
        .filter(|value| !matches!(value, Value::Null))
        .map(|value| text(value).to_string_lossy().into_owned())
}
