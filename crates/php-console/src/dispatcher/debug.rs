//! `PhpConsole\Dispatcher\Debug`: sends debug data to the client.
//!
//! Upstream: php-console/php-console src/PhpConsole/Dispatcher/Debug.php

use std::sync::Weak;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::Value;

use super::{Backtrace, Base, IgnoreTraceCalls, fetch_trace};
use crate::connector::{Connector, DebugMessage, Message, SharedDumper};
use crate::php::text;

/// `Debug`: sends debug data to the client.
#[derive(Debug)]
pub struct Debug {
    base: Base,
    detect_trace_and_source: AtomicBool,
}

impl Debug {
    /// `new Debug($connector, $dumper)`.
    pub fn new(connector: Weak<Connector>, dumper: SharedDumper) -> Self {
        Self {
            base: Base::new(connector, dumper),
            detect_trace_and_source: AtomicBool::new(false),
        }
    }

    /// `$detectTraceAndSource`: autodetect and append trace data to debug.
    pub fn detect_trace_and_source(&self) -> bool {
        self.detect_trace_and_source.load(Ordering::Relaxed)
    }

    /// Sets `$detectTraceAndSource`.
    pub fn set_detect_trace_and_source(&self, detect: bool) {
        self.detect_trace_and_source
            .store(detect, Ordering::Relaxed);
    }

    /// `setDumper($dumper)`.
    pub fn set_dumper(&self, dumper: SharedDumper) {
        self.base.set_dumper(dumper);
    }

    /// Sets the function that stands for `debug_backtrace()`.
    pub fn set_backtrace(&self, backtrace: Backtrace) {
        self.base.set_backtrace(backtrace);
    }

    /// `isActive()`.
    pub fn is_active(&self) -> bool {
        self.base.is_active()
    }

    /// `dispatchDebug($data, $tags, $ignoreTraceCalls)`: `tags` are joined
    /// by dots.
    pub fn dispatch_debug(
        &self,
        data: &Value,
        tags: &Value,
        ignore_trace_calls: &IgnoreTraceCalls,
    ) {
        if self.is_active() {
            let mut message = DebugMessage {
                data: self.base.dump(data),
                ..DebugMessage::default()
            };
            if tags.is_truthy() {
                message.tags = Some(
                    text(tags)
                        .to_string_lossy()
                        .split('.')
                        .map(str::to_owned)
                        .collect(),
                );
            }
            if self.detect_trace_and_source() && *ignore_trace_calls != IgnoreTraceCalls::NoTrace {
                message.trace = Some(fetch_trace(
                    &self.base.backtrace(),
                    &mut message.file,
                    &mut message.line,
                    ignore_trace_calls,
                ));
            }
            self.base.send_message(Message::Debug(message));
        }
    }
}
