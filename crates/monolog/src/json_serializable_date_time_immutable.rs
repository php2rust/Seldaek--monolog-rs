//! `JsonSerializableDateTimeImmutable`: the record date, which shows
//! itself (`jsonSerialize()`, `__toString()`) as ISO 8601, with or
//! without microseconds.
//!
//! Upstream: monolog/monolog src/Monolog/JsonSerializableDateTimeImmutable.php

use std::cmp::Ordering;
use std::fmt;

use php2rs_compatibility_tools::date::{DateError, DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

/// A `DateTimeImmutable` that serializes as `Y-m-d\TH:i:s.uP`, or as
/// `Y-m-d\TH:i:sP` without microseconds. The instant itself always keeps
/// its microseconds.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonSerializableDateTimeImmutable {
    date: DateTimeImmutable,
    use_microseconds: bool,
}

impl JsonSerializableDateTimeImmutable {
    /// The PHP class name.
    pub const CLASS: &'static str = "Monolog\\JsonSerializableDateTimeImmutable";

    /// `new JsonSerializableDateTimeImmutable($useMicroseconds,
    /// $timezone)`: now, in `timezone` or the default zone.
    pub fn new(use_microseconds: bool, timezone: Option<&DateTimeZone>) -> Self {
        let now = DateTimeImmutable::now();
        let date = match timezone {
            Some(zone) => now.set_timezone(zone),
            None => now,
        };
        Self {
            date,
            use_microseconds,
        }
    }

    /// The instant and zone of `date`, serialized with or without
    /// microseconds. PHP builds this with `new` and then `setTimestamp()`
    /// and `setMicrosecond()`.
    pub const fn from_date(use_microseconds: bool, date: DateTimeImmutable) -> Self {
        Self {
            date,
            use_microseconds,
        }
    }

    /// The date.
    pub const fn date(&self) -> &DateTimeImmutable {
        &self.date
    }

    /// Whether `jsonSerialize()` shows microseconds.
    pub const fn uses_microseconds(&self) -> bool {
        self.use_microseconds
    }

    /// `format($format)`.
    pub fn format(&self, format: &str) -> String {
        self.date.format(format)
    }

    /// `getTimezone()`.
    pub fn get_timezone(&self) -> DateTimeZone {
        self.date.get_timezone()
    }

    /// `modify($modifier)`, which keeps the class and the microseconds
    /// setting.
    pub fn modify(&self, modifier: &str) -> Result<Self, DateError> {
        Ok(Self {
            date: self.date.modify(modifier)?,
            use_microseconds: self.use_microseconds,
        })
    }

    /// `jsonSerialize()`.
    pub fn json_serialize(&self) -> String {
        if self.use_microseconds {
            self.date.format("Y-m-d\\TH:i:s.uP")
        } else {
            self.date.format("Y-m-d\\TH:i:sP")
        }
    }

    /// The date as a PHP object value.
    pub fn object(self) -> Value {
        Value::new_object(self)
    }

    /// The date a PHP value holds, if it is this class.
    pub fn of(value: &Value) -> Option<&Self> {
        match value {
            Value::Object(object) => object.downcast_ref::<Self>(),
            _ => None,
        }
    }
}

/// `__toString()`, which is `jsonSerialize()`.
impl fmt::Display for JsonSerializableDateTimeImmutable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.json_serialize())
    }
}

impl PartialOrd for JsonSerializableDateTimeImmutable {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.date.partial_cmp(&other.date)
    }
}

impl PhpObject for JsonSerializableDateTimeImmutable {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    /// What `var_dump()` shows for a date: `date`, `timezone_type`,
    /// `timezone` (the private `useMicroseconds` is not public).
    fn properties(&self) -> PhpArray {
        self.date.properties()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.json_serialize().into())
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        Some(Ok(self.json_serialize().into()))
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            "DateTimeImmutable",
            "DateTimeInterface",
            "JsonSerializable",
            "Stringable",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "jsonserialize" | "__tostring" => Some(Ok(self.json_serialize().into())),
            _ => self.date.call_method(name, arguments),
        }
    }
}
