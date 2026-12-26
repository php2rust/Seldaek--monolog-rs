//! `Monolog\Test\MonologTestCase`: records for tests, and an identity
//! formatter. Its deprecated alias `Monolog\Test\TestCase` is the same
//! helpers.
//!
//! Upstream: monolog/monolog src/Monolog/Test/MonologTestCase.php src/Monolog/Test/TestCase.php

use std::sync::Arc;

use php2rs_compatibility_tools::date;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::serialize::{Classes, unserialize};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, json};
use php2rs_seldaek_monolog::formatter::FormatterInterface;
use php2rs_seldaek_monolog::handler::TestHandler;
use php2rs_seldaek_monolog::throwable::ThrowableObject;
use php2rs_seldaek_monolog::{
    JsonSerializableDateTimeImmutable, Level, LogRecord, SharedProcessor, processor, shared,
};

/// `getRecord()`'s arguments, with its defaults.
pub struct Record {
    /// `$level`: `Level::Warning`.
    pub level: Level,
    /// `$message`: `test`.
    pub message: &'static str,
    /// `$context`: empty.
    pub context: PhpArray,
    /// `$channel`: `test`.
    pub channel: &'static str,
    /// `$datetime`: now, with microseconds.
    pub datetime: Option<JsonSerializableDateTimeImmutable>,
    /// `$extra`: empty.
    pub extra: PhpArray,
}

impl Default for Record {
    fn default() -> Self {
        Self {
            level: Level::Warning,
            message: "test",
            context: PhpArray::new(),
            channel: "test",
            datetime: None,
            extra: PhpArray::new(),
        }
    }
}

impl Record {
    /// `getRecord(...)`.
    pub fn build(self) -> LogRecord {
        LogRecord::new(
            self.datetime
                .unwrap_or_else(|| JsonSerializableDateTimeImmutable::new(true, None)),
            self.channel,
            self.level,
            self.message,
            self.context,
        )
        .with_extra(self.extra)
    }
}

/// `getRecord($level, $message)`.
pub fn get_record(level: Level, message: &'static str) -> LogRecord {
    Record {
        level,
        message,
        ..Record::default()
    }
    .build()
}

/// `getRecord()`.
pub fn record() -> LogRecord {
    Record::default().build()
}

/// `getIdentityFormatter()`: a record's message.
pub struct IdentityFormatter;

impl FormatterInterface for IdentityFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        Ok(record.message.as_str().into())
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        Ok(Value::Array(PhpArray::list(
            records.iter().map(|r| r.message.as_str().into()),
        )))
    }
}

/// A PHP array from pairs.
pub fn array<const N: usize>(pairs: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    array
}

/// A date in UTC, without microseconds when serialized, as a plain
/// `new \DateTimeImmutable('2022-02-22 00:00:00')` record date shows.
pub fn date(text: &str) -> JsonSerializableDateTimeImmutable {
    let zone = date::DateTimeZone::utc();
    JsonSerializableDateTimeImmutable::from_date(
        false,
        date::DateTimeImmutable::new(text, Some(&zone)).unwrap(),
    )
}

/// `date('Y-m-d')`.
pub fn today() -> String {
    date::DateTimeImmutable::now().format("Y-m-d")
}

/// `function ($record) { $record->extra[$key] = $value; return $record; }`.
pub fn extra_processor(key: &'static str, value: Value) -> SharedProcessor {
    shared(processor::from_fn(move |mut record: LogRecord| {
        record.extra.insert(key, value.clone());
        Ok(record)
    }))
}

/// `$record['extra'][$key]`.
pub fn extra(record: &LogRecord, key: &str) -> Value {
    record.extra.get(&key.into()).cloned().unwrap_or_default()
}

/// `new TestHandler()`, shared.
pub fn test_handler() -> Arc<TestHandler> {
    shared(TestHandler::default())
}

/// `new TestHandler($level)`, shared.
pub fn test_handler_at(level: Level) -> Arc<TestHandler> {
    shared(TestHandler::new(level, true).unwrap())
}

/// `getRecord($level, $message)` with a message built at run time.
pub fn record_with(level: Level, message: &str) -> LogRecord {
    let mut record = get_record(level, "");
    message.clone_into(&mut record.message);
    record
}

/// `getMultipleRecords()`: debug, info, notice, warning and error
/// records.
pub fn get_multiple_records() -> Vec<LogRecord> {
    vec![
        get_record(Level::Debug, "debug message 1"),
        get_record(Level::Debug, "debug message 2"),
        get_record(Level::Info, "information"),
        get_record(Level::Warning, "warning"),
        get_record(Level::Error, "error"),
    ]
}

/// `json_decode($json, true)`.
pub fn json_decode(json: &str) -> PhpArray {
    match json::decode_assoc(json.as_bytes(), 512, false).unwrap() {
        Value::Array(array) => array,
        other => panic!("not an array: {other:?}"),
    }
}

/// `$array[$key]`.
pub fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&key.into()).cloned().unwrap_or_default()
}

/// `new \DateTimeImmutable("@0")`, as a record date.
pub fn epoch() -> JsonSerializableDateTimeImmutable {
    date("@0")
}

/// A class whose `__toString()` throws, as `TestToStringError` and
/// `TestJsonNormWithFailingToString` in the formatter tests.
#[derive(Debug)]
pub struct FailingToString {
    /// The class name.
    pub class: &'static str,
    /// The exception `__toString()` throws.
    pub thrown: Thrown,
}

impl PhpObject for FailingToString {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__toString".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__toString")
            .then(|| Err(self.thrown.clone()))
    }
}

/// `unserialize()` of a `Monolog\TestClass` object, a class that does
/// not exist: an incomplete object.
pub fn incomplete_object() -> Value {
    unserialize(
        b"O:17:\"Monolog\\TestClass\":1:{s:23:\"\x00Monolog\\TestClass\x00name\";s:4:\"test\";}",
        &Classes::new(),
        &Registry::default(),
    )
    .unwrap()
}

/// `new \SoapFault('foo', 'bar', 'hello', $detail)`, thrown at
/// `file`:`line`.
pub fn soap_fault(file: &str, line: u32, detail: Value) -> ThrowableObject {
    ThrowableObject::new(Thrown::new("SoapFault", "bar", 0))
        .at(file, i64::from(line))
        .with_property("faultcode", "foo".into())
        .with_property("faultactor", "hello".into())
        .with_property("detail", detail)
}

/// `(object) ['bar' => (object) ['biz' => 'baz'], 'foo' => 'world']`.
pub fn soap_detail_object() -> Value {
    StdClass::object(array([
        ("bar", StdClass::object(array([("biz", "baz".into())]))),
        ("foo", "world".into()),
    ]))
}
