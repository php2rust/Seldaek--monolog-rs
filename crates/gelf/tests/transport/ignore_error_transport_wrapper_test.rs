//! IgnoreErrorTransportWrapperTest.php at graylog2/gelf-php 2.0.2.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/Transport/IgnoreErrorTransportWrapperTest.php

use php2rs_graylog2_gelf_php::transport::{IgnoreErrorTransportWrapper, TransportInterface};

use crate::support::{MockMessage, MockTransport, runtime_exception};

#[test]
fn testSend() {
    let expected_message = MockMessage::default();
    let expected_exception = runtime_exception("");
    let transport = MockTransport::answering(vec![Err(expected_exception.clone())]);
    let wrapper = IgnoreErrorTransportWrapper::new(transport.clone());

    let bytes = wrapper.send(&expected_message).unwrap();
    let last_error = wrapper.get_last_error();

    assert_eq!(
        (0, Some(expected_exception), 1),
        (bytes, last_error, transport.send_count())
    );
}
