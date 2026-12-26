//! `AbstractSyslogHandler`: the syslog facility of the syslog handlers,
//! and their default format.
//!
//! The facility values are the Unix `LOG_*` constants; PHP uses the same
//! numbers for `local0` to `local7` on Windows.
//!
//! Upstream: monolog/monolog src/Monolog/Handler/AbstractSyslogHandler.php

use php2rs_compatibility_tools::value::Thrown;

use crate::formatter::LineFormatter;
use crate::{Level, SharedFormatter, shared};

/// `LOG_KERN`.
pub const LOG_KERN: i64 = 0;
/// `LOG_USER`.
pub const LOG_USER: i64 = 8;
/// `LOG_MAIL`.
pub const LOG_MAIL: i64 = 16;
/// `LOG_DAEMON`.
pub const LOG_DAEMON: i64 = 24;
/// `LOG_AUTH`.
pub const LOG_AUTH: i64 = 32;
/// `LOG_SYSLOG`.
pub const LOG_SYSLOG: i64 = 40;
/// `LOG_LPR`.
pub const LOG_LPR: i64 = 48;
/// `LOG_NEWS`.
pub const LOG_NEWS: i64 = 56;
/// `LOG_UUCP`.
pub const LOG_UUCP: i64 = 64;
/// `LOG_CRON`.
pub const LOG_CRON: i64 = 72;
/// `LOG_AUTHPRIV`.
pub const LOG_AUTHPRIV: i64 = 80;
/// `LOG_LOCAL0`; `local1` to `local7` follow, 8 apart.
pub const LOG_LOCAL0: i64 = 128;

/// The `$facility` argument: a name (`user`, `local0`, ...) or a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Facility {
    /// A facility name, case-insensitive.
    Name(String),
    /// A `LOG_*` value.
    Value(i64),
}

impl From<&str> for Facility {
    fn from(name: &str) -> Self {
        Self::Name(name.to_owned())
    }
}

impl From<i64> for Facility {
    fn from(value: i64) -> Self {
        Self::Value(value)
    }
}

/// `$this->facilities`.
fn facilities() -> Vec<(String, i64)> {
    let mut facilities: Vec<(String, i64)> = [
        ("auth", LOG_AUTH),
        ("authpriv", LOG_AUTHPRIV),
        ("cron", LOG_CRON),
        ("daemon", LOG_DAEMON),
        ("kern", LOG_KERN),
        ("lpr", LOG_LPR),
        ("mail", LOG_MAIL),
        ("news", LOG_NEWS),
        ("syslog", LOG_SYSLOG),
        ("user", LOG_USER),
        ("uucp", LOG_UUCP),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect();
    for (n, value) in (0..8).zip((0..).map(|i| LOG_LOCAL0 + 8 * i)) {
        facilities.push((format!("local{n}"), value));
    }
    facilities
}

/// The constructor's facility check: a known name becomes its value,
/// and a value must be one of the facilities.
pub(crate) fn resolve_facility(facility: Facility) -> Result<i64, Thrown> {
    let facilities = facilities();
    let unknown = |text: String| {
        Thrown::new(
            "UnexpectedValueException",
            format!("Unknown facility value \"{text}\" given"),
            0,
        )
    };
    match facility {
        Facility::Name(name) => {
            let lower = name.to_ascii_lowercase();
            facilities
                .iter()
                .find(|(known, _)| *known == lower)
                .map(|&(_, value)| value)
                .ok_or_else(|| unknown(name))
        }
        Facility::Value(value) => {
            if facilities.iter().any(|&(_, known)| known == value) {
                Ok(value)
            } else {
                Err(unknown(value.to_string()))
            }
        }
    }
}

/// `toSyslogPriority($level)`.
pub(crate) const fn to_syslog_priority(level: Level) -> i64 {
    level.to_rfc5424_level()
}

/// `getDefaultFormatter()`.
pub(crate) fn default_formatter() -> SharedFormatter {
    shared(LineFormatter::new(
        Some("%channel%.%level_name%: %message% %context% %extra%"),
        None,
    ))
}
