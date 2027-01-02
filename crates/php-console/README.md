<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-php-console-php-console

An unofficial Rust port of
[php-console/php-console](https://github.com/barbushin/php-console) 3.1.8:
sends debug data and errors to the PHP Console browser extension in response
headers.

[Documentation](https://docs.rs/php2rs-php-console-php-console) ·
[Source](https://github.com/php2rust/Seldaek--monolog-rs/tree/main/crates/php-console) ·
[Original PHP package](https://github.com/barbushin/php-console)

```toml
[dependencies]
php2rs-php-console-php-console = "0.1.0"
php2rs-compatibility-tools = "0.1.0"
```

```rust
use php2rs_compatibility_tools::value::Value;
use php2rs_php_console_php_console::{Helper, dispatcher::IgnoreTraceCalls};

Helper::register(None, None).unwrap();
// Goes to the browser when the request comes from an active client.
Helper::debug(&Value::Int(42), &"answer".into(), &IgnoreTraceCalls::default());
```

- [What is ported, and how it is checked](docs/port.md)
- [All known differences from PHP](docs/differences.md)

The version is this crate's own version, then the version of php-console/php-console it
ports: `0.1.0+3.1.8`.

MIT; php-console source and tests copyright Sergey Barbushin (see
`LICENSE-UPSTREAM`). Unofficial, not affiliated with or endorsed by the
php-console project.
