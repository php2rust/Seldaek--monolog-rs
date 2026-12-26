# Port notes for `php2rs-graylog2-gelf-php`

Each ported PHP file has a row in this table. Nothing outside it is claimed.
All 89 upstream tests are ported.

| Contract | Source | Evidence |
|---|---|---|
| Messages: version, host, short and full message, timestamp (a float, an int or a date), level (PSR-3 names and syslog numbers, both ways), facility, file and line, additional fields (`id` refused), `toArray()` without empty values | `Message.php`, `MessageInterface.php` | MessageTest (17 of 17) |
| Validation of versions 1.0 and 1.1: required fields, additional field names | `MessageValidator.php`, `MessageValidatorInterface.php` | MessageValidatorTest (all) |
| Publisher: transports (each once), validation before publish, an error when there is no transport | `Publisher.php`, `PublisherInterface.php` | PublisherTest (all) |
| Encoders: JSON (`JSON_UNESCAPED_SLASHES`, `JSON_UNICODE`, `JSON_THROW_ON_ERROR`), compressed JSON (zlib through `flate2`, levels -1 to 9) | `Encoder/*.php` | JsonEncoderTest, CompressedJsonEncoderTest (all) |
| StreamSocketClient: lazy `tcp://`, `udp://`, `ssl://` and `tls://` sockets, connect timeout, stream context (`socket.bindto` through `socket2`; `ssl` options `verify_peer`, `verify_peer_name`, `allow_self_signed`, `cafile`, `peer_name` through rustls with Mozilla's root certificates; `allow_self_signed` accepts only a certificate that is its own issuer, and still checks its dates, signature and name), PHP's error texts | `Transport/StreamSocketClient.php` | StreamSocketClientTcpTest, StreamSocketClientUdpTest (all, on local sockets) |
| Transports: UDP (chunks with the GELF chunk header and at most 128 chunks), TCP (null-byte terminated, SSL on port 12202), HTTP (raw HTTP/1.1 POST, gzip for compressed encoders, basic authentication, proxy, 202 answer required, keep-alive), SSL options and their stream context; the ignore-error, retry and keep-alive retry wrappers | `Transport/*.php` | UdpTransportTest, TcpTransportTest, HttpTransportTest, SslOptionsTest, IgnoreErrorTransportWrapperTest, RetryTransportWrapperTest, KeepAliveRetryTransportWrapperTest (all) |
| AMQP transport: the name of the queue as the routing key, persistent messages for a durable queue. The `amqp` feature adds an exchange and a queue on the `lapin` crate | `Transport/AmqpTransport.php` | no upstream test; `amqp_transport_test.rs`, also on a RabbitMQ server when one runs on `localhost:5672` |
| Logger: PSR-3 (through php2rs-php-fig-log), `{key}` placeholders, context values as strings, ints, floats, JSON, `[object (Class)]`, `NULL` or `[resource]`, the default context, an `exception` entry's line, file and chain in the full message | `Logger.php` | LoggerTest (all) |
