# Differences between `php2rs-php-console-php-console` and php-console/php-console

This is the complete list of the known differences between `php2rs-php-console-php-console` and
php-console/php-console 3.1.8. Each one has its reason, and the test that fixes the behaviour of
the port. "Types" in the column "Test" means that the compiler enforces it.

Review: 2026-12-26. Approved by the owner on 2026-12-26.
Each difference has an issue in this repository.

| No. | In PHP | In this port | Reason | Test | Issue |
|---|---|---|---|---|---|
| 1 | The client can send PHP code, and the server runs it (`EvalProvider`, `Dispatcher\Evaluate`) | The port checks the request and its signature, but never runs code | A Rust program cannot run PHP code | `tests/connector_test.rs`; 34 `n/a` tests | [#74](https://github.com/php2rust/Seldaek--monolog-rs/issues/74) |
| 2 | The library reads superglobals, and calls `header()`, `setcookie()` and `echo` | It calls the `Environment` trait, which the server implements. `CliEnvironment` is the command line | Rust has no global request | `tests/connector_test.rs` | [#75](https://github.com/php2rust/Seldaek--monolog-rs/issues/75) |
| 3 | The library registers shutdown functions | The program calls `Connector::on_shut_down()` and `Handler::check_fatal_error_on_shut_down()` when it ends | Rust has no shutdown functions | `tests/connector_test.rs`, `tests/handler_test.rs` | [#76](https://github.com/php2rust/Seldaek--monolog-rs/issues/76) |
| 4 | The connector, the helper and the handler belong to the request | They belong to the thread | A Rust server handles many requests in one process | `tests/helper_test.rs` | [#77](https://github.com/php2rust/Seldaek--monolog-rs/issues/77) |
| 5 | `debug_backtrace()` gives the calls and the position of a debug message | A dispatcher gets them from a function that the program sets. Without one, there are no calls | Rust has no PHP call stack | `tests/dispatcher/debug_test.rs` | [#78](https://github.com/php2rust/Seldaek--monolog-rs/issues/78) |
| 6 | `Handler` gets every PHP error, with its file and line | It gets the errors that the ports raise with the `error_handler` module of `php2rs-compatibility-tools`. Only a caller of `handle_error()` can give the file and the line | Rust has no PHP errors | `tests/handler_test.rs` | [#79](https://github.com/php2rust/Seldaek--monolog-rs/issues/79) |
| 7 | `Handler` gets the uncaught exceptions | The program gives the error that ends it to `uncaught_exception()`, which calls the current handler | Rust has no uncaught exceptions | `tests/handler_test.rs` | [#80](https://github.com/php2rust/Seldaek--monolog-rs/issues/80) |
| 8 | `Handler::start()` sets `display_errors` to off | No equivalent | No port prints errors | None | [#81](https://github.com/php2rust/Seldaek--monolog-rs/issues/81) |
| 9 | The dumper finds a callback that names a class (`['Class', 'method']`) | It finds only a callback that has an object | Rust has no table of PHP classes | `tests/dumper_test.rs` | [#82](https://github.com/php2rust/Seldaek--monolog-rs/issues/82) |
| 10 | The short class `PC` is an alias of `Helper`, and `PC::tag($var)` works for all names | Use `Helper::call("tag", …)`. A program can write `use … Helper as PC` | Rust has no `__callStatic()` | `tests/helper_test.rs` | [#83](https://github.com/php2rust/Seldaek--monolog-rs/issues/83) |
| 11 | There are storages for Memcache and MongoDB | There are not. A program can implement the storage trait | The file and session storages do the same work with no server | `tests/storage` | [#84](https://github.com/php2rust/Seldaek--monolog-rs/issues/84) |
| 12 | `OldVersionAdapter` keeps the functions of version 1 and 2 | Not ported | Only old PHP programs use them | None | [#85](https://github.com/php2rust/Seldaek--monolog-rs/issues/85) |
