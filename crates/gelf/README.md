# php2rs-graylog2-gelf-php

A port of [graylog2/gelf-php](https://github.com/bzikarsky/gelf-php) 2.0.2
to Rust, with the behaviour of the PHP package: GELF messages for Graylog,
their validation, and the UDP, TCP, HTTP and AMQP transports.

```rust
use php2rs_graylog2_gelf_php::{Message, MessageInterface};

let mut message = Message::new();
message.set_short_message(Some("disk almost full".into()));
assert_eq!(message.get_version(), "1.1");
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
