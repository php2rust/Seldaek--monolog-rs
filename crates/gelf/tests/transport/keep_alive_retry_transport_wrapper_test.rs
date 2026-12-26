//! KeepAliveRetryTransportWrapperTest.php at graylog2/gelf-php 2.0.2.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/Transport/KeepAliveRetryTransportWrapperTest.php

use php2rs_compatibility_tools::value::Thrown;
use php2rs_graylog2_gelf_php::Message;
use php2rs_graylog2_gelf_php::transport::{KeepAliveRetryTransportWrapper, TransportInterface};

use crate::support::{MockTransport, runtime_exception};

/// `FAILURE_MESSAGE`.
const FAILURE_MESSAGE: &str =
    "Graylog-Server didn't answer properly, expected 'HTTP/1.x 202 Accepted', response is ''";

/// Sends with a transport that answers `results`: the answer and the
/// number of tries.
fn send(results: Vec<Result<usize, Thrown>>) -> (Result<usize, String>, usize) {
    let transport = MockTransport::answering(results);
    let wrapper = KeepAliveRetryTransportWrapper::new(transport.clone());
    let result = wrapper
        .send(&Message::new())
        .map_err(|error| error.message.to_string_lossy().into_owned());
    (result, transport.send_count())
}

#[test]
fn testSendSuccess() {
    assert_eq!((Ok(42), 1), send(vec![Ok(42)]));
}

#[test]
fn testSendSuccessAfterRetry() {
    assert_eq!(
        (Ok(42), 2),
        send(vec![Err(runtime_exception(FAILURE_MESSAGE)), Ok(42)])
    );
}

#[test]
fn testSendFailTwiceWithoutResponse() {
    let (result, tries) = send(vec![
        Err(runtime_exception(FAILURE_MESSAGE)),
        Err(runtime_exception(FAILURE_MESSAGE)),
    ]);
    assert_eq!(
        (true, 2),
        (result.unwrap_err().contains("response is ''"), tries)
    );
}

#[test]
fn testSendFailWithUnmanagedException() {
    assert_eq!(
        (Err("foo".to_owned()), 1),
        send(vec![Err(runtime_exception("foo"))])
    );
}
