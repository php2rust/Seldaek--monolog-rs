//! WithMonologChannelTest.php at monolog/monolog e371dd28.
//!
//! Not ported: `testOnConstructorParameter`, which reads the attribute
//! from a constructor parameter through PHP reflection.
//!
//! Upstream: monolog/monolog tests/Monolog/Attribute/WithMonologChannelTest.php

use php2rs_seldaek_monolog::attribute::WithMonologChannel;

#[test]
fn test() {
    let attribute = WithMonologChannel::new("fixture");
    assert_eq!("fixture", attribute.channel);
}
