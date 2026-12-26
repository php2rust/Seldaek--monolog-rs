# Differences between `php2rs-graylog2-gelf-php` and graylog2/gelf-php

This is the complete list of the known differences between `php2rs-graylog2-gelf-php` and
graylog2/gelf-php 2.0.2. Each one has its reason, and the test that fixes the behaviour of
the port. "Types" in the column "Test" means that the compiler enforces it.

Review: 2026-12-26. Approved by the owner on 2026-12-26.
Each difference has an issue in this repository.

| No. | In PHP | In this port | Reason | Test | Issue |
|---|---|---|---|---|---|
| 1 | The id of a UDP chunk is a part of `md5(uniqid())` | The id is 8 random bytes of the system | GELF asks only for a unique id | `tests/transport/udp_transport_test.rs` | [#36](https://github.com/php2rust/Seldaek--monolog-rs/issues/36) |
| 2 | TLS uses OpenSSL | TLS uses rustls. `SslOptions` keeps the `ciphers` list, but the socket does not use it | rustls has no OpenSSL cipher lists | `tests/transport/ssl_options_test.rs`, `tests/transport/tcp_transport_test.rs` | [#37](https://github.com/php2rust/Seldaek--monolog-rs/issues/37) |
| 3 | The root certificates of the system check a server | The root certificates of Mozilla check it, unless `cafile` names others | The same result on all systems | `tests/transport/stream_socket_client_tcp_test.rs` | [#38](https://github.com/php2rust/Seldaek--monolog-rs/issues/38) |
| 4 | `Logger::log()` takes any level, and throws what the publisher throws | `log_value()` does this. The methods of the PSR-3 trait take a `LogLevel`, and give no error | The types of `php2rs-php-fig-log` | `tests/logger_test.rs` | [#39](https://github.com/php2rust/Seldaek--monolog-rs/issues/39) |
| 5 | An exception in the context of a PSR-3 call has a file, a line and a trace | A Rust error there has none of them | A Rust error does not know them | `tests/logger_test.rs` | [#40](https://github.com/php2rust/Seldaek--monolog-rs/issues/40) |
| 6 | `AmqpTransport` takes the `AMQPExchange` and `AMQPQueue` of the amqp extension | It takes two traits. The `amqp` feature implements them for the `lapin` crate; the program says if the queue is durable | The extension exists only for PHP | `tests/transport/amqp_transport_test.rs` | [#41](https://github.com/php2rust/Seldaek--monolog-rs/issues/41) |
