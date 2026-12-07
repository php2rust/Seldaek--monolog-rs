# php-console

Private workspace crate: a port of
[php-console/php-console](https://github.com/barbushin/php-console) 3.1.8
(`aa1d71d4`), the server library of the PHP Console Chrome extension that
Monolog's PHPConsoleHandler uses. No Rust crate does the same job: a
search of crates.io for "php-console" and "php console" finds none. The
PHP Console protocol (version 5) is kept as PHP sends it. MIT;
php-console source and tests copyright Sergey Barbushin (see
`LICENSE-UPSTREAM`). Unofficial, not affiliated with or endorsed by the
php-console project.

Each PHP file ported adds a row here; nothing outside this table is claimed.

| Contract | Source | Evidence |
|---|---|---|
| Connector: client detection from the client cookie (protocol 5), the server cookie, the default instance, dispatchers and dumper, allowed IP masks, password authorization (SHA-256 keys and tokens), SSL-only mode, headers limit, server encoding (through `encoding_rs`), sources base path, messages kept until shutdown and sent in the `PHP-Console` header or postponed to a storage, postponed response requests. Eval requests are checked (authorization and signature) but never run | `Connector.php` (with its message, auth and trace classes), `Auth.php` | ConnectorTest (7 of 9) |
| Dumper: level, items count, item size and dump size limits, objects with their protected and private properties, recursion, binary data, callbacks of objects | `Dumper.php` | DumperTest (10 of 11) |
| Dispatchers: debug messages (tags, source and trace detection, calls ignored by number or class prefixes), error and exception messages (codes to error names, repeated sources, previous exceptions) | `Dispatcher.php`, `Dispatcher/Debug.php`, `Dispatcher/Errors.php` | DebugTest (8 of 8), ErrorsTest (13 of 13) |
| Storages: file (locked JSON keys list, the document root check) and session | `Storage.php`, `Storage/AllKeysList.php`, `Storage/ExpiringKeyValue.php`, `Storage/File.php`, `Storage/Session.php` | Storage Test (3 of 3, file and session cases), FileTest (2 of 2) |
| Helper: registration and short debug calls; PSR-3 logger | `Helper.php`, `PsrLogger.php` | HelperTest (9 of 14), PsrLoggerTest (2 of 3) |

Differences from PHP:

- PHP's superglobals, `header()`, `setcookie()`, `echo`, `$_SESSION` and
  `headers_sent()` are the `Environment` trait; `CliEnvironment` is the
  command line. Shutdown functions are an explicit `on_shut_down()`.
- `debug_backtrace()` is a `Backtrace` function on a dispatcher, which
  gives no calls unless one is set: Rust has no PHP call stack.
- A class-name callback (`['Class', 'method']`) needs PHP's class table,
  so the dumper detects only callbacks of objects.

Not ported: `Handler.php` (PHP error, exception and shutdown handlers),
`EvalProvider.php` and `Dispatcher/Evaluate.php` (they run PHP code),
`OldVersionAdapter.php`, and the Memcache and MongoDB storages. The
`Remote` tests need a PHP web server and the client emulator, so they
are `n/a`. The per-test status is in `parity/php-console/php-console.tsv`.
