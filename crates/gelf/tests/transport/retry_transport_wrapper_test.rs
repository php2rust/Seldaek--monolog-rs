//! RetryTransportWrapperTest.php at graylog2/gelf-php 2.0.2.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/Transport/RetryTransportWrapperTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;
use php2rs_graylog2_gelf_php::Message;
use php2rs_graylog2_gelf_php::transport::{
    RetryTransportWrapper, SharedTransport, TransportInterface,
};

use crate::support::{MockTransport, runtime_exception};

#[test]
fn testGetTransport() {
    let transport: SharedTransport = MockTransport::answering(Vec::new());
    let wrapper = RetryTransportWrapper::new(transport.clone(), 1, None);
    assert!(Arc::ptr_eq(&transport, wrapper.get_transport()));
}

/// Sends with a transport that fails with `foo`, then `bar`: the error
/// and the number of tries.
fn send_failing(
    wrapper: impl FnOnce(SharedTransport) -> RetryTransportWrapper,
) -> (PhpString, usize) {
    let transport = MockTransport::answering(vec![
        Err(runtime_exception("foo")),
        Err(runtime_exception("bar")),
    ]);
    let wrapper = wrapper(transport.clone());
    let error = wrapper.send(&Message::new()).unwrap_err();
    (error.message, transport.send_count())
}

#[test]
fn testWithoutMatcher() {
    assert_eq!(
        (PhpString::from("bar"), 2),
        send_failing(|transport| RetryTransportWrapper::new(transport, 1, None))
    );
}

#[test]
fn testWithMatcher() {
    assert_eq!(
        (PhpString::from("bar"), 2),
        send_failing(|transport| RetryTransportWrapper::new(
            transport,
            1,
            Some(Box::new(|_| true))
        ))
    );
}

#[test]
fn testWithFalseMatcher() {
    assert_eq!(
        (PhpString::from("foo"), 1),
        send_failing(|transport| {
            RetryTransportWrapper::new(transport, 1, Some(Box::new(|_| false)))
        })
    );
}
