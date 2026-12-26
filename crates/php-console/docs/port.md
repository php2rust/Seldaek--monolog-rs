# Port notes for `php2rs-php-console-php-console`

Each ported PHP file has a row in this table. Nothing outside it is claimed.
Of 140 upstream tests, 77 are ported and 63 are `n/a`: 34 run PHP code, 25 need
a PHP web server, and 4 have no meaning in Rust.

| Contract | Source | Evidence |
|---|---|---|
| Connector: client detection from the client cookie (protocol 5), the server cookie, the default instance, dispatchers and dumper, allowed IP masks, password authorization (SHA-256 keys and tokens), SSL-only mode, headers limit, server encoding (through `encoding_rs`), sources base path, messages kept until shutdown and sent in the `PHP-Console` header or postponed to a storage, postponed response requests. Eval requests are checked (authorization and signature) but never run | `Connector.php` (with its message, auth and trace classes), `Auth.php` | ConnectorTest (7 of 9) |
| Dumper: level, items count, item size and dump size limits, objects with their protected and private properties, recursion, binary data, callbacks of objects | `Dumper.php` | DumperTest (10 of 11) |
| Dispatchers: debug messages (tags, source and trace detection, calls ignored by number or class prefixes), error and exception messages (codes to error names, repeated sources, previous exceptions) | `Dispatcher.php`, `Dispatcher/Debug.php`, `Dispatcher/Errors.php` | DebugTest (8 of 8), ErrorsTest (13 of 13) |
| Storages: file (locked JSON keys list, the document root check) and session | `Storage.php`, `Storage/AllKeysList.php`, `Storage/ExpiringKeyValue.php`, `Storage/File.php`, `Storage/Session.php` | Storage Test (3 of 3, file and session cases), FileTest (2 of 2) |
| Handler: errors, uncaught exceptions and debug data to the client, the handlers that it replaced, the levels, the limit of three nested errors, the last error at the end of the program | `Handler.php` | HandlerTest (20 of 20; the 4 `Remote` ones need a PHP web server) |
| Helper: registration, the handler and short debug calls; PSR-3 logger | `Helper.php`, `PsrLogger.php` | HelperTest (12 of 14), PsrLoggerTest (2 of 3) |
