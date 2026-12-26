//! SslOptionsTest.php at graylog2/gelf-php 2.0.2.
//!
//! Upstream: graylog2/gelf-php tests/Gelf/Test/Transport/SslOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_graylog2_gelf_php::transport::SslOptions;

use crate::support::array;

#[test]
fn testState() {
    let mut options = SslOptions::default();

    // test sane defaults
    let defaults = (
        options.get_verify_peer(),
        options.get_verify_peer_name(),
        options.get_allow_self_signed(),
        options.get_ca_file().map(str::to_owned),
        options.get_ciphers().map(str::to_owned),
    );

    // test setters
    options.set_verify_peer(false);
    options.set_verify_peer_name(false);
    options.set_allow_self_signed(true);
    options.set_ca_file(Some("/path/to/ca"));
    options.set_ciphers(Some("ALL:!ADH:@STRENGTH"));

    assert_eq!(
        (
            (true, true, false, None, None),
            (
                false,
                false,
                true,
                Some("/path/to/ca".to_owned()),
                Some("ALL:!ADH:@STRENGTH".to_owned())
            )
        ),
        (
            defaults,
            (
                options.get_verify_peer(),
                options.get_verify_peer_name(),
                options.get_allow_self_signed(),
                options.get_ca_file().map(str::to_owned),
                options.get_ciphers().map(str::to_owned),
            )
        )
    );
}

/// `['ssl' => $options]`.
fn ssl(options: PhpArray) -> PhpArray {
    array([("ssl", Value::Array(options))])
}

#[test]
fn testToStreamContext() {
    let mut options = SslOptions::default();
    let defaults = options.to_stream_context(None);

    options.set_verify_peer(false);
    options.set_verify_peer_name(false);
    options.set_allow_self_signed(true);
    options.set_ca_file(Some("/path/to/ca"));
    options.set_ciphers(Some("ALL:!ADH:@STRENGTH"));
    let set = options.to_stream_context(None);

    options.set_ca_file(None);
    options.set_ciphers(None);
    let unset = options.to_stream_context(None);

    assert_eq!(
        [
            ssl(array([
                ("verify_peer", true.into()),
                ("verify_peer_name", true.into()),
                ("allow_self_signed", false.into()),
            ])),
            ssl(array([
                ("verify_peer", false.into()),
                ("verify_peer_name", false.into()),
                ("allow_self_signed", true.into()),
                ("cafile", "/path/to/ca".into()),
                ("ciphers", "ALL:!ADH:@STRENGTH".into()),
            ])),
            ssl(array([
                ("verify_peer", false.into()),
                ("verify_peer_name", false.into()),
                ("allow_self_signed", true.into()),
            ])),
        ],
        [defaults, set, unset]
    );
}

#[test]
fn testToStreamContextWithHostname() {
    let mut options = SslOptions::default();
    let host = "test.local";
    let fields = |context: &PhpArray| {
        let Some(Value::Array(ssl)) = context.get(&"ssl".into()) else {
            return (None, None, None);
        };
        (
            ssl.get(&"SNI_enabled".into()).cloned(),
            ssl.get(&"CN_match".into()).cloned(),
            ssl.get(&"peer_name".into()).cloned(),
        )
    };

    options.set_verify_peer(false);
    let unverified = fields(&options.to_stream_context(Some(host)));

    options.set_verify_peer(true);
    let verified = fields(&options.to_stream_context(Some(host)));

    let expected = (Some(Value::Bool(true)), None, Some(Value::from(host)));
    assert_eq!((expected.clone(), expected), (unverified, verified));
}
