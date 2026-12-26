//! CompressedJsonEncoderTest.php at graylog2/gelf-php 2.0.2.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/Encoder/CompressedJsonEncoderTest.php

use std::io::Read as _;

use flate2::read::ZlibDecoder;
use php2rs_compatibility_tools::value::{Value, json};
use php2rs_graylog2_gelf_php::encoder::{CompressedJsonEncoder, EncoderInterface};

use crate::support::{MockMessage, array};

#[test]
fn testEncode() {
    let test_data = array([("foo", "bar".into())]);
    let message = MockMessage {
        to_array: test_data.clone(),
        ..MockMessage::default()
    };
    let bytes = CompressedJsonEncoder::default().encode(&message).unwrap();

    // check that it's uncompressable
    let mut json = Vec::new();
    ZlibDecoder::new(bytes.as_slice())
        .read_to_end(&mut json)
        .unwrap();

    // check that there is JSON inside, with our data array; and for a
    // valid zlib-compressed string
    let data = json::decode_assoc(&json, 512, false).unwrap();
    assert_eq!(
        (&[0x78_u8, 0x9c][..], Value::Array(test_data)),
        (&bytes[..2], data)
    );
}
