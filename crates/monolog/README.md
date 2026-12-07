# Monolog

Private workspace crate: a port of `monolog/monolog` 3.12.1 (`d7059e4c`), as installed by
symfony/demo. MIT; Monolog source and tests copyright Jordi Boggiano.
Unofficial, not affiliated with or endorsed by the Monolog project or PHP.

First the core: the logger, records, levels, the three base formatters and
the most common handlers. The other handlers, formatters and processors, and
the ErrorHandler, are not ported yet. Each PHP file ported adds a row here;
nothing outside this table is claimed.

PHP objects are handles, so handlers, formatters and processors are shared
(`SharedHandler`, `SharedFormatter`, `SharedProcessor`) and keep their state
behind a lock. A formatter is configured before it is shared.

| Contract | Source | Evidence |
|---|---|---|
| Levels: values, names, `fromName()` / `fromValue()`, comparisons, PSR-3 and RFC 5424 mapping; level names, numbers and PSR-3 levels as a level spec, with Monolog's error for an unknown one | `Level.php`, `Logger.php` (`toMonologLevel()`) | Through LoggerTest and the handler tests |
| Log records: fields, `with()`, `toArray()`, array access | `LogRecord.php`, `JsonSerializableDateTimeImmutable.php` | Through the formatter and handler tests |
| Logger: name and `withName()`, handler and processor stacks, `addRecord()` with bubbling, processors and the exception handler, microsecond timestamps, timezone and clock, the logging loop guard (per thread), `close()` and `reset()`, PSR-3 `LoggerInterface` | `Logger.php`, `ResettableInterface.php`, `Processor/ProcessorInterface.php` | LoggerTest (40 of 45, 3 `n/a`) |
| JSON encoding with Monolog's flags and its retries on errors, UTF-8 cleanup, `ini` byte shorthand, `canonicalizePath()` | `Utils.php` (`jsonEncode()`, `handleJsonError()`, `detectAndCleanUtf8()`, `expandIniShorthandBytes()`, `canonicalizePath()`) | UtilsTest (4 of 9) |
| NormalizerFormatter: scalars, arrays, objects, dates, exceptions with previous exceptions and traces, depth and item limits, base path, JSON output | `Formatter/NormalizerFormatter.php`, `Formatter/FormatterInterface.php` | NormalizerFormatterTest (15 of 35) |
| LineFormatter: format strings, date formats, inline line breaks, empty context and extra, stack traces (with a parser and indentation), maximum level name length, batches | `Formatter/LineFormatter.php` | LineFormatterTest (20 of 21) |
| JsonFormatter: batch modes (JSON, newlines), appended newline, empty context and extra, stack traces | `Formatter/JsonFormatter.php` | JsonFormatterTest (17 of 20) |
| Handler base: level and bubble, processors, formatters, batches, reset | `Handler/Handler.php`, `Handler/HandlerInterface.php`, `Handler/AbstractHandler.php`, `Handler/AbstractProcessingHandler.php`, `Handler/ProcessableHandlerInterface.php`, `Handler/ProcessableHandlerTrait.php`, `Handler/FormattableHandlerInterface.php`, `Handler/FormattableHandlerTrait.php` | AbstractHandlerTest (4 of 4), AbstractProcessingHandlerTest (9 of 10, 1 `n/a`) |
| TestHandler: records by level, `hasRecord*()` lookups (with PCRE patterns), clear, reset | `Handler/TestHandler.php` | TestHandlerTest (3 of 3), and every test that uses it |
| NullHandler and NoopHandler | `Handler/NullHandler.php`, `Handler/NoopHandler.php` | NullHandlerTest (2 of 3, 1 `n/a`), NoopHandlerTest (2 of 2) |
| StreamHandler: streams from a resource or a URL, directory creation, file permissions, locking, open mode, chunk size from the memory limit, retry after a write error, close | `Handler/StreamHandler.php` | StreamHandlerTest (14 of 19, 2 `n/a`) |

`n/a` tests check PHP-only behavior: `serialize()`, Fibers, and type errors
that Rust rejects at compile time. The per-test status is in
`parity/monolog/monolog.tsv`.
