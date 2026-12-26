//! Test doubles: PHPUnit's mocks of the GELF interfaces.
//!
//! Upstream: none

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_graylog2_gelf_php::encoder::EncoderInterface;
use php2rs_graylog2_gelf_php::transport::{SocketClient, TransportInterface};
use php2rs_graylog2_gelf_php::{MessageInterface, MessageValidatorInterface};

/// `createMock(MessageInterface::class)`: every getter answers its
/// empty value, `toArray()` the given data.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MockMessage {
    pub version: String,
    pub host: String,
    pub short_message: Option<PhpString>,
    pub additionals: PhpArray,
    pub to_array: PhpArray,
}

impl MessageInterface for MockMessage {
    fn get_version(&self) -> String {
        self.version.clone()
    }

    fn get_host(&self) -> String {
        self.host.clone()
    }

    fn get_short_message(&self) -> Option<PhpString> {
        self.short_message.clone()
    }

    fn get_full_message(&self) -> Option<PhpString> {
        None
    }

    fn get_timestamp(&self) -> f64 {
        0.0
    }

    fn get_level(&self) -> Result<&'static str, Thrown> {
        Ok("")
    }

    fn get_syslog_level(&self) -> Result<i64, Thrown> {
        Ok(0)
    }

    fn get_additional(&self, key: &str) -> Result<Value, Thrown> {
        Ok(self
            .additionals
            .get(&key.into())
            .cloned()
            .unwrap_or(Value::Null))
    }

    fn has_additional(&self, key: &str) -> bool {
        self.additionals.get(&key.into()).is_some()
    }

    fn get_all_additionals(&self) -> PhpArray {
        self.additionals.clone()
    }

    fn to_array(&self) -> Result<PhpArray, Thrown> {
        Ok(self.to_array.clone())
    }
}

/// `createMock(EncoderInterface::class)` whose `encode()` answers the
/// given bytes.
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one answer per EncoderInterface method"
)]
pub struct MockEncoder {
    pub encoded: Vec<u8>,
    pub no_null_byte: bool,
    pub compressed: bool,
}

impl EncoderInterface for MockEncoder {
    fn encode(&self, _message: &dyn MessageInterface) -> Result<Vec<u8>, Thrown> {
        Ok(self.encoded.clone())
    }

    fn is_no_null_byte(&self) -> bool {
        self.no_null_byte
    }

    fn is_compressed(&self) -> bool {
        self.compressed
    }
}

/// What the [`MockSocketClient`] saw.
#[derive(Debug, Default)]
pub struct SocketCalls {
    pub writes: Vec<Vec<u8>>,
    pub reads: VecDeque<Vec<u8>>,
    pub read_count: usize,
    pub closes: usize,
    pub connect_timeout: i64,
    pub set_connect_timeouts: Vec<i64>,
    pub contexts: Vec<PhpArray>,
}

/// `createMock(StreamSocketClient::class)`: keeps its calls; `read()`
/// answers the queued responses, then nothing.
#[derive(Debug, Default, Clone)]
pub struct MockSocketClient {
    pub calls: Arc<Mutex<SocketCalls>>,
}

impl SocketClient for MockSocketClient {
    fn write(&mut self, buffer: &[u8]) -> Result<usize, Thrown> {
        self.calls.lock().unwrap().writes.push(buffer.to_vec());
        Ok(buffer.len())
    }

    fn read(&mut self, _byte_count: usize) -> Result<Vec<u8>, Thrown> {
        let mut calls = self.calls.lock().unwrap();
        calls.read_count += 1;
        Ok(calls.reads.pop_front().unwrap_or_default())
    }

    fn close(&mut self) {
        self.calls.lock().unwrap().closes += 1;
    }

    fn is_closed(&self) -> bool {
        true
    }

    fn get_connect_timeout(&self) -> i64 {
        self.calls.lock().unwrap().connect_timeout
    }

    fn set_connect_timeout(&mut self, timeout: i64) -> Result<(), Thrown> {
        self.calls
            .lock()
            .unwrap()
            .set_connect_timeouts
            .push(timeout);
        Ok(())
    }

    fn get_context(&self) -> PhpArray {
        PhpArray::new()
    }

    fn set_context(&mut self, context: PhpArray) -> Result<(), Thrown> {
        self.calls.lock().unwrap().contexts.push(context);
        Ok(())
    }
}

/// `createMock(TransportInterface::class)`: answers the queued results
/// in turn (then 0) and keeps the messages it got.
#[derive(Debug, Default)]
pub struct MockTransport {
    pub results: Mutex<VecDeque<Result<usize, Thrown>>>,
    pub sent: Mutex<Vec<String>>,
}

impl MockTransport {
    /// A transport that answers `results` in turn.
    pub fn answering(results: Vec<Result<usize, Thrown>>) -> Arc<Self> {
        Arc::new(Self {
            results: Mutex::new(results.into()),
            sent: Mutex::new(Vec::new()),
        })
    }

    /// How many times `send()` was called.
    pub fn send_count(&self) -> usize {
        self.sent.lock().unwrap().len()
    }
}

impl TransportInterface for MockTransport {
    fn send(&self, message: &dyn MessageInterface) -> Result<usize, Thrown> {
        self.sent.lock().unwrap().push(format!("{message:?}"));
        self.results.lock().unwrap().pop_front().unwrap_or(Ok(0))
    }
}

/// `createMock(MessageValidatorInterface::class)` whose `validate()`
/// answers the given result.
#[derive(Debug)]
pub struct MockValidator {
    pub valid: bool,
    pub calls: Arc<Mutex<usize>>,
}

impl MessageValidatorInterface for MockValidator {
    fn validate(
        &self,
        _message: &dyn MessageInterface,
        _reason: &mut String,
    ) -> Result<bool, Thrown> {
        *self.calls.lock().unwrap() += 1;
        Ok(self.valid)
    }
}

/// A `RuntimeException` with a message.
pub fn runtime_exception(message: &str) -> Thrown {
    Thrown::new("RuntimeException", message, 0)
}

/// An array from string-keyed pairs.
pub fn array<const N: usize>(pairs: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    array
}
