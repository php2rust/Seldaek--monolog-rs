//! `Gelf\Encoder`: messages as JSON, or as zlib-compressed JSON.
//!
//! Upstream: graylog2/gelf-php src/Gelf/Encoder/EncoderInterface.php src/Gelf/Encoder/NoNullByteEncoderInterface.php src/Gelf/Encoder/JsonEncoder.php src/Gelf/Encoder/CompressedJsonEncoder.php

use std::any::Any;
use std::fmt;
use std::io::Write as _;
#[expect(
    clippy::disallowed_types,
    reason = "a transport and its caller share the encoder object"
)]
use std::sync::Arc;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use php2rs_compatibility_tools::value::{Thrown, Value, json};

use crate::MessageInterface;

/// `EncoderInterface`: how a message becomes the bytes that a transport sends.
pub trait EncoderInterface: fmt::Debug + Send + Sync + Any {
    /// `encode($message)`: the bytes to send.
    fn encode(&self, message: &dyn MessageInterface) -> Result<Vec<u8>, Thrown>;

    /// `$encoder instanceof NoNullByteEncoderInterface`: the output
    /// never holds a null byte, so a TCP transport can end a message
    /// with one.
    fn is_no_null_byte(&self) -> bool {
        false
    }

    /// `$encoder instanceof CompressedJsonEncoder`: an HTTP transport
    /// then sends `Content-Encoding: gzip`.
    fn is_compressed(&self) -> bool {
        false
    }
}

/// An encoder, shared as PHP shares the object.
#[expect(
    clippy::disallowed_types,
    reason = "a transport and its caller share the encoder object"
)]
pub type SharedEncoder = Arc<dyn EncoderInterface>;

/// An encoder as a [`SharedEncoder`].
#[expect(
    clippy::disallowed_types,
    reason = "a transport and its caller share the encoder object"
)]
pub fn shared_encoder(encoder: impl EncoderInterface) -> SharedEncoder {
    Arc::new(encoder)
}

/// `JsonEncoder`: `json_encode()` of `toArray()`, with unescaped slashes
/// and Unicode; an encoding error is a `JsonException`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JsonEncoder;

impl JsonEncoder {
    /// `jsonEncode($data)` with `JSON_THROW_ON_ERROR`: an error is a
    /// `JsonException` with PHP's message and code.
    fn json_encode(data: &Value) -> Result<Vec<u8>, Thrown> {
        let flags =
            json::JSON_UNESCAPED_SLASHES | json::JSON_UNESCAPED_UNICODE | json::JSON_THROW_ON_ERROR;
        match json::encode(data, flags, 512) {
            Ok(encoded) => Ok(encoded.json.unwrap_or_default().into_bytes()),
            Err(json::EncodeFailure::Thrown(thrown)) => Err(thrown),
            Err(json::EncodeFailure::Json { error, previous }) => {
                let exception = Thrown::new("JsonException", error.message(), error.code());
                Err(match previous {
                    Some(previous) => exception.append_previous(previous),
                    None => exception,
                })
            }
        }
    }
}

impl EncoderInterface for JsonEncoder {
    fn encode(&self, message: &dyn MessageInterface) -> Result<Vec<u8>, Thrown> {
        Self::json_encode(&Value::Array(message.to_array()?))
    }

    fn is_no_null_byte(&self) -> bool {
        true
    }
}

/// `CompressedJsonEncoder`: the JSON, `gzcompress()`ed (zlib).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompressedJsonEncoder {
    compression_level: i32,
}

impl CompressedJsonEncoder {
    /// `CompressedJsonEncoder::DEFAULT_COMPRESSION_LEVEL`: zlib's default.
    pub const DEFAULT_COMPRESSION_LEVEL: i32 = -1;

    /// `new CompressedJsonEncoder($compressionLevel)`: zlib levels from 0 (no
    /// compression) to 9, or -1 for the default of zlib.
    pub const fn new(compression_level: i32) -> Self {
        Self { compression_level }
    }
}

impl Default for CompressedJsonEncoder {
    fn default() -> Self {
        Self::new(Self::DEFAULT_COMPRESSION_LEVEL)
    }
}

impl EncoderInterface for CompressedJsonEncoder {
    fn is_compressed(&self) -> bool {
        true
    }

    /// A level outside -1 to 9 is a `ValueError`, as `gzcompress()`
    /// gives.
    fn encode(&self, message: &dyn MessageInterface) -> Result<Vec<u8>, Thrown> {
        let json = JsonEncoder.encode(message)?;
        let level = match self.compression_level {
            -1 => Compression::default(),
            level @ 0..=9 => Compression::new(level.unsigned_abs()),
            level => {
                return Err(Thrown::new(
                    "ValueError",
                    format!(
                        "gzcompress(): Argument #2 ($level) must be between -1 and 9, {level} given"
                    ),
                    0,
                ));
            }
        };
        let mut encoder = ZlibEncoder::new(Vec::new(), level);
        encoder
            .write_all(&json)
            .and_then(|()| encoder.finish())
            .map_err(|error| Thrown::new("RuntimeException", error.to_string(), 0))
    }
}
