# graylog-gelf

Private workspace crate (library name `gelf`): a port of
[graylog2/gelf-php](https://github.com/bzikarsky/gelf-php) 2.0.2
(`d592ca54`), the GELF library that Monolog's GelfHandler uses. No Rust
crate does the same job: `gelf` 0.5 has had no release since 2020, and
`gelf_logger` and `tracing-gelf` are logging backends, not a message,
encoder and transport library. MIT; gelf-php source and tests copyright
Benjamin Zikarsky (see `LICENSE-UPSTREAM`). Unofficial, not affiliated
with or endorsed by the gelf-php or Graylog projects.

Each PHP file ported adds a row here; nothing outside this table is claimed.

| Contract | Source | Evidence |
|---|---|---|
| Messages: version, host, short and full message, timestamp (a float, an int or a date), level (PSR-3 names and syslog numbers, both ways), facility, file and line, additional fields (`id` refused), `toArray()` without empty values | `Message.php`, `MessageInterface.php` | MessageTest (17 of 17) |
| Validation of versions 1.0 and 1.1: required fields, additional field names | `MessageValidator.php`, `MessageValidatorInterface.php` | MessageValidatorTest (all) |
| Publisher: transports (each once), validation before publish, an error when there is no transport | `Publisher.php`, `PublisherInterface.php` | PublisherTest (all) |
| Encoders: JSON (`JSON_UNESCAPED_SLASHES`, `JSON_UNICODE`, `JSON_THROW_ON_ERROR`), compressed JSON (zlib through `flate2`, levels -1 to 9) | `Encoder/*.php` | JsonEncoderTest, CompressedJsonEncoderTest (all) |
| StreamSocketClient: lazy `tcp://`, `udp://`, `ssl://` and `tls://` sockets, connect timeout, stream context (`socket.bindto` through `socket2`; `ssl` options `verify_peer`, `verify_peer_name`, `allow_self_signed`, `cafile`, `peer_name` through rustls with Mozilla's root certificates; `allow_self_signed` accepts only a certificate that is its own issuer, and still checks its dates, signature and name), PHP's error texts | `Transport/StreamSocketClient.php` | StreamSocketClientTcpTest, StreamSocketClientUdpTest (all, on local sockets) |
| Transports: UDP (chunks with the GELF chunk header and at most 128 chunks), TCP (null-byte terminated, SSL on port 12202), HTTP (raw HTTP/1.1 POST, gzip for compressed encoders, basic authentication, proxy, 202 answer required, keep-alive), SSL options and their stream context; the ignore-error, retry and keep-alive retry wrappers | `Transport/*.php` | UdpTransportTest, TcpTransportTest, HttpTransportTest, SslOptionsTest, IgnoreErrorTransportWrapperTest, RetryTransportWrapperTest, KeepAliveRetryTransportWrapperTest (all) |
| Logger: PSR-3 (through psr-log), `{key}` placeholders, context values as strings, ints, floats, JSON, `[object (Class)]`, `NULL` or `[resource]`, the default context, an `exception` entry's line, file and chain in the full message | `Logger.php` | LoggerTest (all) |

Differences from PHP:

- A UDP chunk's message id is 8 random bytes from `getrandom`; PHP takes
  them from `md5(uniqid())`. GELF requires only that the id is unique.
- OpenSSL's `ciphers` list has no rustls equivalent; `SslOptions` keeps
  it and puts it in the stream context, but the socket does not read it.
- `Logger::log_value()` is PSR-3's `log()` with any level and a PHP
  context; psr-log's `LoggerInterface` takes a `LogLevel`, and its
  methods drop what the publisher throws, as PSR-3 methods return
  nothing. A Rust error in a psr-log context is an exception object with
  no file, line or trace.
- PHPUnit's mocks and reflection on protected properties are replaced by
  test doubles of the interfaces and by `set_socket_client()`.

Not ported: `Transport/AmqpTransport.php` (no tests). The per-test
status is in `parity/graylog2/gelf-php.tsv`.
