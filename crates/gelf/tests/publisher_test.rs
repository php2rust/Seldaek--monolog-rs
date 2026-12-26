//! PublisherTest.php at graylog2/gelf-php 2.0.2. The mocked transports
//! and validator are test doubles that count their calls.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/PublisherTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::PhpString;
use php2rs_graylog2_gelf_php::transport::SharedTransport;
use php2rs_graylog2_gelf_php::{Publisher, PublisherInterface};

use crate::support::{MockMessage, MockTransport, MockValidator};

/// `setUp()`: two transports and a validator that answers `valid`.
fn set_up(
    valid: bool,
) -> (
    Arc<MockTransport>,
    Arc<MockTransport>,
    Arc<Mutex<usize>>,
    Publisher,
) {
    let transport_a = MockTransport::answering(Vec::new());
    let transport_b = MockTransport::answering(Vec::new());
    let calls = Arc::new(Mutex::new(0));
    let validator = MockValidator {
        valid,
        calls: Arc::clone(&calls),
    };
    let publisher = Publisher::new(
        Some(transport_a.clone() as SharedTransport),
        Some(Box::new(validator)),
    );
    (transport_a, transport_b, calls, publisher)
}

#[test]
fn testPublish() {
    let (transport_a, _, calls, publisher) = set_up(true);
    publisher.publish(&MockMessage::default()).unwrap();
    assert_eq!((1, 1), (transport_a.send_count(), *calls.lock().unwrap()));
}

#[test]
fn testPublishErrorOnInvalid() {
    let (_, _, calls, publisher) = set_up(false);
    let error = publisher.publish(&MockMessage::default()).unwrap_err();
    assert_eq!(
        (
            "RuntimeException",
            PhpString::from("Message is invalid: "),
            1
        ),
        (error.class.as_str(), error.message, *calls.lock().unwrap())
    );
}

#[test]
fn testMissingTransport() {
    let validator = MockValidator {
        valid: true,
        calls: Arc::default(),
    };
    let publisher = Publisher::new(None, Some(Box::new(validator)));
    let count = publisher.get_transports().len();
    let error = publisher.publish(&MockMessage::default()).unwrap_err();
    assert_eq!(
        (
            0,
            "RuntimeException",
            PhpString::from("Publisher requires at least one transport")
        ),
        (count, error.class.as_str(), error.message)
    );
}

#[test]
fn testMultipleTransports() {
    let (transport_a, transport_b, calls, mut publisher) = set_up(true);
    publisher.add_transport(transport_b.clone());
    publisher.publish(&MockMessage::default()).unwrap();
    assert_eq!(
        (1, 1, 1),
        (
            transport_a.send_count(),
            transport_b.send_count(),
            *calls.lock().unwrap()
        )
    );
}

#[test]
fn testGetTransports() {
    let (transport_a, transport_b, _, _) = set_up(true);
    let mut publisher = Publisher::new(
        None,
        Some(Box::new(MockValidator {
            valid: true,
            calls: Arc::default(),
        })),
    );
    let mut counts = vec![publisher.get_transports().len()];
    publisher.add_transport(transport_a.clone());
    counts.push(publisher.get_transports().len());
    publisher.add_transport(transport_b);
    counts.push(publisher.get_transports().len());
    publisher.add_transport(transport_a);
    counts.push(publisher.get_transports().len());
    assert_eq!(vec![0, 1, 2, 2], counts);
}
