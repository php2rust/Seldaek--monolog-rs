//! JsonEncoderTest.php at graylog2/gelf-php 2.0.2.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/Encoder/JsonEncoderTest.php

use php2rs_compatibility_tools::value::{Value, json};
use php2rs_graylog2_gelf_php::encoder::{EncoderInterface, JsonEncoder};

use crate::support::{MockMessage, array};

#[test]
fn testEncode() {
    let test_data = array([("foo", "bar".into())]);
    let message = MockMessage {
        to_array: test_data.clone(),
        ..MockMessage::default()
    };
    let json = JsonEncoder.encode(&message).unwrap();

    // check that there is JSON inside
    let data = json::decode_assoc(&json, 512, false).unwrap();

    // check that we have our data array
    assert_eq!(Value::Array(test_data), data);
}

#[test]
fn testUnicodeEncode() {
    let message = MockMessage {
        to_array: array([("foo", "бар".into())]),
        ..MockMessage::default()
    };
    let json = JsonEncoder.encode(&message).unwrap();
    assert_eq!("{\"foo\":\"бар\"}".as_bytes(), json.as_slice());
}
