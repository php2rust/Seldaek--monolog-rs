<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-seldaek-monolog

An unofficial Rust port of
[monolog/monolog](https://github.com/Seldaek/monolog) 3.14.0: the Monolog
logger with its handlers, formatters and processors.

[Documentation](https://docs.rs/php2rs-seldaek-monolog) ·
[Source](https://github.com/php2rust/Seldaek--monolog-rs/tree/main/crates/monolog) ·
[Original PHP package](https://github.com/Seldaek/monolog)

```toml
[dependencies]
php2rs-seldaek-monolog = "0.1.0"
php2rs-php-fig-log = "0.1.0"
```

```rust
use std::sync::Arc;

use php2rs_php_fig_log::LoggerInterface;
use php2rs_seldaek_monolog::handler::TestHandler;
use php2rs_seldaek_monolog::{Level, Logger};

let handler = Arc::new(TestHandler::new(Level::Debug, true).unwrap());
let logger = Logger::new("app");
logger.push_handler(handler.clone());
logger.warning("disk almost full", Vec::new());
assert!(handler.has_records(Level::Warning).unwrap());
```

Optional features add the clients of some services: `amqp` (the `lapin`
crate), `dynamodb` and `sqs` (the AWS crates), `mongodb` (the `mongodb`
crate).

- [What is ported, and how it is checked](docs/port.md)
- [All known differences from PHP](docs/differences.md)

The version is this crate's own version, then the version of monolog/monolog it
ports: `0.1.0+3.14.0`.

MIT; Monolog source and tests copyright Jordi Boggiano. Unofficial, not
affiliated with or endorsed by the Monolog project or PHP.
