<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-graylog2-gelf-php

An unofficial Rust port of
[graylog2/gelf-php](https://github.com/bzikarsky/gelf-php) 2.0.2: GELF
messages for Graylog over UDP, TCP, HTTP and AMQP, and a PSR-3 logger.

[Documentation](https://docs.rs/php2rs-graylog2-gelf-php) ·
[Source](https://github.com/php2rust/Seldaek--monolog-rs/tree/main/crates/gelf) ·
[Original PHP package](https://github.com/bzikarsky/gelf-php)

```toml
[dependencies]
php2rs-graylog2-gelf-php = "0.1.0"
```

```rust
use php2rs_graylog2_gelf_php::transport::{UdpTransport, shared_transport};
use php2rs_graylog2_gelf_php::{Message, MessageInterface, Publisher, PublisherInterface};

let mut message = Message::new();
message.set_short_message(Some("The disk is almost full.".into()));
assert_eq!(message.get_version(), "1.1");

// UDP needs no answer from the server.
let transport = UdpTransport::new("127.0.0.1", 12201, UdpTransport::CHUNK_SIZE_LAN).unwrap();
let publisher = Publisher::new(Some(shared_transport(transport)), None);
publisher.publish(&message).unwrap();
```

The optional feature `amqp` adds an exchange and a queue on the `lapin`
crate for `AmqpTransport`.

- [What is ported, and how it is checked](docs/port.md)
- [All known differences from PHP](docs/differences.md)

The version is this crate's own version, then the version of graylog2/gelf-php it
ports: `0.1.0+2.0.2`.

MIT; gelf-php source and tests copyright Benjamin Zikarsky (see
`LICENSE-UPSTREAM`). Unofficial, not affiliated with or endorsed by the
gelf-php or Graylog projects.
