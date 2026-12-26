//! `Level`: the log levels, as RFC 5424 describes them, and
//! `Logger::toMonologLevel()`'s inputs ([`LevelSpec`]).
//!
//! Upstream: monolog/monolog src/Monolog/Level.php

use std::fmt;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Thrown, Value, numeric};
use php2rs_php_fig_log::LogLevel;

/// The log levels. The discriminant is the PHP enum's backing value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    /// Detailed debug information.
    Debug = 100,
    /// Interesting events. Examples: user logs in, SQL logs.
    Info = 200,
    /// Uncommon events.
    Notice = 250,
    /// Exceptional occurrences that are not errors. Examples: use of
    /// deprecated APIs, poor use of an API, undesirable things that are
    /// not necessarily wrong.
    Warning = 300,
    /// Runtime errors.
    Error = 400,
    /// Critical conditions. Example: application component unavailable,
    /// unexpected exception.
    Critical = 500,
    /// Action must be taken immediately. Example: entire website down,
    /// database unavailable, etc. This should trigger the SMS alerts and
    /// wake you up.
    Alert = 550,
    /// Urgent alert.
    Emergency = 600,
}

impl Level {
    /// The PHP class of the enum.
    pub const CLASS: &'static str = "Monolog\\Level";

    /// `Level::cases()`, from the least to the most severe.
    pub const CASES: [Self; 8] = [
        Self::Debug,
        Self::Info,
        Self::Notice,
        Self::Warning,
        Self::Error,
        Self::Critical,
        Self::Alert,
        Self::Emergency,
    ];

    /// `Level::VALUES`.
    pub const VALUES: [i64; 8] = [100, 200, 250, 300, 400, 500, 550, 600];

    /// `Level::NAMES`.
    pub const NAMES: [&'static str; 8] = [
        "DEBUG",
        "INFO",
        "NOTICE",
        "WARNING",
        "ERROR",
        "CRITICAL",
        "ALERT",
        "EMERGENCY",
    ];

    /// `Level::fromName($name)`: the name in any case. Another name is
    /// PHP's `UnhandledMatchError`.
    pub fn from_name(name: &str) -> Result<Self, Thrown> {
        match name.to_ascii_lowercase().as_str() {
            "debug" => Ok(Self::Debug),
            "info" => Ok(Self::Info),
            "notice" => Ok(Self::Notice),
            "warning" => Ok(Self::Warning),
            "error" => Ok(Self::Error),
            "critical" => Ok(Self::Critical),
            "alert" => Ok(Self::Alert),
            "emergency" => Ok(Self::Emergency),
            _ => Err(Thrown::new(
                "UnhandledMatchError",
                format!("Unhandled match case '{}'", name.to_ascii_lowercase()),
                0,
            )),
        }
    }

    /// `Level::fromValue($value)` (`Level::from()`): another value is
    /// PHP's `ValueError`.
    pub fn from_value(value: i64) -> Result<Self, Thrown> {
        Self::try_from_value(value).ok_or_else(|| {
            Thrown::new(
                "ValueError",
                format!("{value} is not a valid backing value for enum Monolog\\Level"),
                0,
            )
        })
    }

    /// `Level::tryFrom($value)`.
    pub fn try_from_value(value: i64) -> Option<Self> {
        Self::CASES.into_iter().find(|level| level.value() == value)
    }

    /// `$level->value`.
    pub const fn value(self) -> i64 {
        self as i64
    }

    /// The case as a PHP value: a `Monolog\Level` enum case, as a record's
    /// context holds it.
    pub fn object(self) -> Value {
        let cases: Vec<(String, Option<Value>)> = Self::CASES
            .iter()
            .map(|level| {
                (
                    level.case_name().to_owned(),
                    Some(Value::Int(level.value())),
                )
            })
            .collect();
        EnumCase::declare(Self::CLASS, &cases)
            .into_iter()
            .nth(self.index())
            .map_or(Value::Null, |case| Value::Object(case.object()))
    }

    /// The position of the case in [`Self::CASES`].
    const fn index(self) -> usize {
        match self {
            Self::Debug => 0,
            Self::Info => 1,
            Self::Notice => 2,
            Self::Warning => 3,
            Self::Error => 4,
            Self::Critical => 5,
            Self::Alert => 6,
            Self::Emergency => 7,
        }
    }

    /// `$level->name`, the PHP case name (`Debug`).
    pub const fn case_name(self) -> &'static str {
        match self {
            Self::Debug => "Debug",
            Self::Info => "Info",
            Self::Notice => "Notice",
            Self::Warning => "Warning",
            Self::Error => "Error",
            Self::Critical => "Critical",
            Self::Alert => "Alert",
            Self::Emergency => "Emergency",
        }
    }

    /// `includes($level)`: true when `level` is this level or more
    /// severe. `Level::Info->includes(Level::Error)` is true.
    pub const fn includes(self, level: Self) -> bool {
        self.value() <= level.value()
    }

    /// `isHigherThan($level)`.
    pub const fn is_higher_than(self, level: Self) -> bool {
        self.value() > level.value()
    }

    /// `isLowerThan($level)`.
    pub const fn is_lower_than(self, level: Self) -> bool {
        self.value() < level.value()
    }

    /// `getName()`: the monolog name in capitals (`DEBUG`).
    pub const fn get_name(self) -> &'static str {
        match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Notice => "NOTICE",
            Self::Warning => "WARNING",
            Self::Error => "ERROR",
            Self::Critical => "CRITICAL",
            Self::Alert => "ALERT",
            Self::Emergency => "EMERGENCY",
        }
    }

    /// `toPsrLogLevel()`.
    pub const fn to_psr_log_level(self) -> LogLevel {
        match self {
            Self::Debug => LogLevel::Debug,
            Self::Info => LogLevel::Info,
            Self::Notice => LogLevel::Notice,
            Self::Warning => LogLevel::Warning,
            Self::Error => LogLevel::Error,
            Self::Critical => LogLevel::Critical,
            Self::Alert => LogLevel::Alert,
            Self::Emergency => LogLevel::Emergency,
        }
    }

    /// `toRFC5424Level()`: 7 (debug) to 0 (emergency).
    pub const fn to_rfc5424_level(self) -> i64 {
        match self {
            Self::Debug => 7,
            Self::Info => 6,
            Self::Notice => 5,
            Self::Warning => 4,
            Self::Error => 3,
            Self::Critical => 2,
            Self::Alert => 1,
            Self::Emergency => 0,
        }
    }

    /// `fromRFC5424Level($level)`: another severity than 0 to 7 is an
    /// `InvalidArgumentException`.
    pub fn from_rfc5424_level(level: i64) -> Result<Self, Thrown> {
        Self::from_rfc5424(level).ok_or_else(|| {
            Thrown::new(
                "InvalidArgumentException",
                format!(
                    "RFC 5424 level \"{level}\" is not defined, use one of: 0, 1, 2, 3, 4, 5, 6, 7"
                ),
                0,
            )
        })
    }

    /// The level of an RFC 5424 severity (0 to 7), as `Logger::log()` and
    /// `addRecord()` read an integer level first.
    pub(crate) const fn from_rfc5424(value: i64) -> Option<Self> {
        match value {
            7 => Some(Self::Debug),
            6 => Some(Self::Info),
            5 => Some(Self::Notice),
            4 => Some(Self::Warning),
            3 => Some(Self::Error),
            2 => Some(Self::Critical),
            1 => Some(Self::Alert),
            0 => Some(Self::Emergency),
            _ => None,
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.get_name())
    }
}

impl From<LogLevel> for Level {
    fn from(level: LogLevel) -> Self {
        match level {
            LogLevel::Debug => Self::Debug,
            LogLevel::Info => Self::Info,
            LogLevel::Notice => Self::Notice,
            LogLevel::Warning => Self::Warning,
            LogLevel::Error => Self::Error,
            LogLevel::Critical => Self::Critical,
            LogLevel::Alert => Self::Alert,
            LogLevel::Emergency => Self::Emergency,
        }
    }
}

/// A level as Monolog's methods accept it (`int|string|Level`): a
/// [`Level`], its value (`400`), or a name (`"error"`, `"ERROR"`, a
/// numeric string). [`LevelSpec::to_level`] is
/// `Logger::toMonologLevel()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LevelSpec {
    /// A `Level` case.
    Level(Level),
    /// An integer level value.
    Int(i64),
    /// A level name or a numeric string.
    Name(String),
}

impl LevelSpec {
    /// `Logger::toMonologLevel($level)`. An unknown name or value is
    /// `Psr\Log\InvalidArgumentException`.
    pub fn to_level(&self) -> Result<Level, Thrown> {
        match self {
            Self::Level(level) => Ok(*level),
            Self::Int(value) => {
                Level::try_from_value(*value).ok_or_else(|| not_defined(&value.to_string()))
            }
            Self::Name(name) => {
                if numeric::is_numeric(name.as_bytes()) {
                    let value = numeric::string_to_int(name.as_bytes());
                    return Level::try_from_value(value).ok_or_else(|| not_defined(name));
                }
                // strtr(substr($level, 0, 1), 'dinweca', 'DINWECA')
                // . strtolower(substr($level, 1)), then the case of that
                // name, if there is one (constant names are exact).
                let bytes = name.as_bytes();
                let mut case = Vec::with_capacity(bytes.len());
                if let Some((first, rest)) = bytes.split_first() {
                    case.push(match first {
                        b'd' | b'i' | b'n' | b'w' | b'e' | b'c' | b'a' => {
                            first.to_ascii_uppercase()
                        }
                        other => *other,
                    });
                    case.extend(rest.iter().map(u8::to_ascii_lowercase));
                }
                Level::CASES
                    .into_iter()
                    .find(|level| level.case_name().as_bytes() == case.as_slice())
                    .ok_or_else(|| not_defined(name))
            }
        }
    }
}

/// `'Level "'.$level.'" is not defined, use one of: '.implode(', ',
/// [...Level::NAMES, ...Level::VALUES])`.
fn not_defined(level: &str) -> Thrown {
    let names = Level::NAMES.map(str::to_owned);
    let values = Level::CASES.map(|level| level.value().to_string());
    Thrown::new(
        "Psr\\Log\\InvalidArgumentException",
        format!(
            "Level \"{level}\" is not defined, use one of: {}",
            [names, values].concat().join(", ")
        ),
        0,
    )
}

impl From<Level> for LevelSpec {
    fn from(level: Level) -> Self {
        Self::Level(level)
    }
}

impl From<LogLevel> for LevelSpec {
    fn from(level: LogLevel) -> Self {
        Self::Level(level.into())
    }
}

impl From<i64> for LevelSpec {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<&str> for LevelSpec {
    fn from(name: &str) -> Self {
        Self::Name(name.to_owned())
    }
}

impl From<String> for LevelSpec {
    fn from(name: String) -> Self {
        Self::Name(name)
    }
}
