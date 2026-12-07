//! WithMonologChannelTest.php at monolog/monolog d7059e4c.
//!
//! Not ported: `testOnConstructorParameter`, which reads the attribute
//! from a constructor parameter through PHP reflection.
//!
//! Upstream: monolog/monolog tests/Monolog/Attribute/WithMonologChannelTest.php

use monolog::attribute::WithMonologChannel;

#[test]
fn test() {
    let attribute = WithMonologChannel::new("fixture");
    assert_eq!("fixture", attribute.channel);
}
