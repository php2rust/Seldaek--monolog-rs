# Monolog

Private workspace crate: a port of `monolog/monolog` 3.12.1 (`d7059e4c`), as installed by
symfony/demo. MIT; Monolog source and tests copyright Jordi Boggiano.
Unofficial, not affiliated with or endorsed by the Monolog project or PHP.

First the core: the logger, records, levels, the three base formatters and
the most common handlers, then the processors, the handlers that wrap
other handlers, the other formatters, and the file, syslog and process
handlers. The other handlers,
IntrospectionProcessor (it reads PHP's call stack), the formatters that
build objects of other libraries (Elastica, Gelf, MongoDB) and the
ErrorHandler are not ported yet. Each PHP file ported adds a row here;
nothing outside this table is claimed.

PHP objects are handles, so handlers, formatters and processors are shared
(`SharedHandler`, `SharedFormatter`, `SharedProcessor`) and keep their state
behind a lock. A formatter is configured before it is shared.

| Contract | Source | Evidence |
|---|---|---|
| Levels: values, names, `fromName()` / `fromValue()`, comparisons, PSR-3 and RFC 5424 mapping; level names, numbers and PSR-3 levels as a level spec, with Monolog's error for an unknown one | `Level.php`, `Logger.php` (`toMonologLevel()`) | Through LoggerTest and the handler tests |
| Log records: fields, `with()`, `toArray()`, array access | `LogRecord.php`, `JsonSerializableDateTimeImmutable.php` | Through the formatter and handler tests |
| Logger: name and `withName()`, handler and processor stacks, `addRecord()` with bubbling, processors and the exception handler, microsecond timestamps, timezone and clock, the logging loop guard (per thread), `close()` and `reset()`, PSR-3 `LoggerInterface` | `Logger.php`, `ResettableInterface.php`, `Processor/ProcessorInterface.php` | LoggerTest (40 of 45, 3 `n/a`) |
| Registry: loggers by name, found by name or by instance, replace, remove, clear. PHP's static array is a static list behind a lock, shared by all threads; `Registry::name()` (`__callStatic()`) is `get_instance("name")` | `Registry.php` | RegistryTest (7 of 7) |
| Attributes as values: `AsMonologProcessor` (channel, handler, method, priority), `WithMonologChannel` (channel). PHP reads them through reflection; here a container declares them | `Attribute/AsMonologProcessor.php`, `Attribute/WithMonologChannel.php` | AsMonologProcessorTest (1 of 1), WithMonologChannelTest (1 of 2, 1 `n/a`: reflection) |
| Class names without the declaration site of anonymous classes; JSON encoding with Monolog's flags and its retries on errors, UTF-8 cleanup, `ini` byte shorthand, `canonicalizePath()`, `unwrapFormatter()`. `getSensitiveParameterNames()` reads PHP attributes through reflection; here a class declares its `#[\SensitiveParameter]` constructor parameters, and how to read them, with `declare_sensitive_parameters()` | `Utils.php` | UtilsTest (9 of 9) |
| NormalizerFormatter: scalars, arrays, objects, dates, exceptions with previous exceptions and traces, depth and item limits, base path, JSON output | `Formatter/NormalizerFormatter.php`, `Formatter/FormatterInterface.php` | NormalizerFormatterTest (15 of 35) |
| LineFormatter: format strings, date formats, inline line breaks, empty context and extra, stack traces (with a parser and indentation), maximum level name length, batches | `Formatter/LineFormatter.php` | LineFormatterTest (20 of 21) |
| JsonFormatter: batch modes (JSON, newlines), appended newline, empty context and extra, stack traces | `Formatter/JsonFormatter.php` | JsonFormatterTest (17 of 20) |
| JsonFormatter subclasses: LogglyFormatter (`timestamp`), LogmaticFormatter (`hostname`, `appname`, `@marker`), GoogleCloudLoggingFormatter (`severity`, `time`) | `Formatter/LogglyFormatter.php`, `Formatter/LogmaticFormatter.php`, `Formatter/GoogleCloudLoggingFormatter.php` | LogglyFormatterTest (2 of 2), LogmaticFormatterTest (1 of 1), GoogleCloudLoggingFormatterTest (2 of 2) |
| ScalarFormatter, LogstashFormatter (event format, host name, extra and context keys), ElasticsearchFormatter (index and type), FluentdFormatter (`[tag, timestamp, message]`, level in the tag) | `Formatter/ScalarFormatter.php`, `Formatter/LogstashFormatter.php`, `Formatter/ElasticsearchFormatter.php`, `Formatter/FluentdFormatter.php` | ScalarFormatterTest (3 of 3), LogstashFormatterTest (6 of 6), ElasticsearchFormatterTest (2 of 2), FluentdFormatterTest (3 of 3) |
| ChromePHPFormatter, WildfireFormatter (console entries, file and line, tables; no batches), FlowdockFormatter (tags, short subject), SyslogFormatter (RFC 5424 header), HtmlFormatter (title in the level's color, tables). PHP's ChromePHP and Wildfire formatters also remove `file` and `line` from the caller's record; here the record does not change | `Formatter/ChromePHPFormatter.php`, `Formatter/WildfireFormatter.php`, `Formatter/FlowdockFormatter.php`, `Formatter/SyslogFormatter.php`, `Formatter/HtmlFormatter.php` | ChromePHPFormatterTest (4 of 4), WildfireFormatterTest (5 of 5), FlowdockFormatterTest (2 of 2), SyslogFormatterTest (1 of 1); HtmlFormatter through RedactingFormatterTest |
| RedactingFormatter: sensitive keys masked in the record (case-insensitive, nested), their values and the sensitive object properties (and their JSON and HTML spellings) removed from the output, patterns, the record dropped when a pattern fails; `WrappingFormatterInterface` | `Formatter/RedactingFormatter.php`, `Formatter/WrappingFormatterInterface.php` | RedactingFormatterTest (31 of 35, 4 `n/a`: reference cycles, and a message that is not UTF-8) |
| Handler base: level and bubble, processors, formatters, batches, reset | `Handler/Handler.php`, `Handler/HandlerInterface.php`, `Handler/AbstractHandler.php`, `Handler/AbstractProcessingHandler.php`, `Handler/ProcessableHandlerInterface.php`, `Handler/ProcessableHandlerTrait.php`, `Handler/FormattableHandlerInterface.php`, `Handler/FormattableHandlerTrait.php` | AbstractHandlerTest (4 of 4), AbstractProcessingHandlerTest (9 of 10, 1 `n/a`) |
| TestHandler: records by level, `hasRecord*()` lookups (with PCRE patterns), clear, reset | `Handler/TestHandler.php` | TestHandlerTest (3 of 3), and every test that uses it |
| NullHandler and NoopHandler | `Handler/NullHandler.php`, `Handler/NoopHandler.php` | NullHandlerTest (2 of 3, 1 `n/a`), NoopHandlerTest (2 of 2) |
| StreamHandler: streams from a resource or a URL, directory creation, file permissions, locking, open mode, chunk size from the memory limit, retry after a write error, close | `Handler/StreamHandler.php` | StreamHandlerTest (14 of 19, 2 `n/a`) |
| PsrLogMessageProcessor: `{key}` placeholders from the context (scalars, `Stringable`, dates with or without a format, enum cases, objects, arrays, resources), removal of used context fields | `Processor/PsrLogMessageProcessor.php` | PsrLogMessageProcessorTest (3 of 3) |
| ClosureContextProcessor: a context of one closure is replaced by what it returns, or by the error it throws. A `php_value` `Closure` cannot throw; another object of class `Closure` is called through `__invoke` | `Processor/ClosureContextProcessor.php` | ClosureContextProcessorTest (4 of 4) |
| TagProcessor, UidProcessor (random ids from the system source, reset), WebProcessor (server variables from an array, or the process environment as PHP's CLI `$_SERVER`; default, listed and mapped fields) | `Processor/TagProcessor.php`, `Processor/UidProcessor.php`, `Processor/WebProcessor.php` | TagProcessorTest (2 of 2), UidProcessorTest (2 of 2), WebProcessorTest (7 of 8, 1 `n/a`) |
| GitProcessor and MercurialProcessor (branch and commit or revision, read once per process), HostnameProcessor, ProcessIdProcessor, LoadAverageProcessor (none on Windows, as in PHP) | `Processor/GitProcessor.php`, `Processor/MercurialProcessor.php`, `Processor/HostnameProcessor.php`, `Processor/ProcessIdProcessor.php`, `Processor/LoadAverageProcessor.php` | GitProcessorTest (2 of 2), HostnameProcessorTest (1 of 1), ProcessIdProcessorTest (1 of 1), LoadAverageProcessorTest (2 of 2); MercurialProcessorTest (0 of 1: it changes the working directory, which Rust tests share) |
| Memory processors. PHP reports its own allocator's memory; these report the physical memory of the process, and the peak is the largest value read so far | `Processor/MemoryProcessor.php`, `Processor/MemoryUsageProcessor.php`, `Processor/MemoryPeakUsageProcessor.php` | MemoryUsageProcessorTest (2 of 2), MemoryPeakUsageProcessorTest (2 of 2) |
| Group handlers: every handler gets each record (GroupHandler), errors ignored (WhatFailureGroupHandler), or the next handler is tried until one succeeds (FallbackGroupHandler); processors, batches, close, reset, formatter for all | `Handler/GroupHandler.php`, `Handler/WhatFailureGroupHandler.php`, `Handler/FallbackGroupHandler.php` | GroupHandlerTest (7 of 8, 1 `n/a`), WhatFailureGroupHandlerTest (8 of 9, 1 `n/a`), FallbackGroupHandlerTest (9 of 9) |
| HandlerWrapper. PHP throws `LogicException` for a processor or formatter call when the nested handler takes none; here the wrapper takes processors or a formatter only when its nested handler does | `Handler/HandlerWrapper.php` | HandlerWrapperTest (3 of 3) |
| BufferHandler: buffer with a limit (drop the oldest, or flush), level, processors, flush and close, a new nested handler. PHP flushes at the end of the request; here when the handler is dropped | `Handler/BufferHandler.php` | BufferHandlerTest (8 of 8) |
| DeduplicationHandler: the store file of `timestamp:LEVEL:message` lines, duplicates within the time, cleanup of old entries | `Handler/DeduplicationHandler.php` | DeduplicationHandlerTest (5 of 5) |
| FilterHandler (level range or list), FingersCrossedHandler (activation by level, by channel or by a strategy; buffer size, stop buffering, passthru level), SamplingHandler (one record in `factor`, from the system's random source), OverflowHandler (thresholds by level). A nested handler can be made on first use by a closure | `Handler/FilterHandler.php`, `Handler/FingersCrossedHandler.php`, `Handler/FingersCrossed/*.php`, `Handler/SamplingHandler.php`, `Handler/OverflowHandler.php` | FilterHandlerTest (8 of 9, 1 `n/a`), FingersCrossedHandlerTest (15 of 16, 1 `n/a`), SamplingHandlerTest (1 of 1), OverflowHandlerTest (4 of 4) |
| RotatingFileHandler: one file per day, month or year, filename and date formats, removal of the oldest files (glob pattern hook), timezone, next rotation at midnight | `Handler/RotatingFileHandler.php` | RotatingFileHandlerTest (14 of 16, 2 `n/a`: PHP stream wrappers) |
| PsrHandler (records to a PSR-3 logger, with a formatter and extra), ErrorLogHandler (`error_log()` message types, expanded newlines; the write is a hook) | `Handler/PsrHandler.php`, `Handler/ErrorLogHandler.php` | PsrHandlerTest (3 of 3), ErrorLogHandlerTest (2 of 2) |
| ProcessHandler: records to a command's standard input, working directory, errors from the command's standard error, close | `Handler/ProcessHandler.php` | ProcessHandlerTest (6 of 8, 2 `n/a`: mocks of protected methods) |
| SocketHandler: `tcp://` (or no scheme), `udp://`, `ssl://` and `tls://` (rustls), `unix://` and `udg://` connections; connection, stream and writing timeouts, persistence (`close()` keeps the socket; no reuse between processes), chunk size, retry of partial writes, PHP's errors. PHP's protected stream methods are a replaceable `SocketTransport` and `SocketStream` | `Handler/SocketHandler.php` | SocketHandlerTest (21 of 21), and a write to a local TCP listener |
| Socket handlers: LogEntriesHandler, InsightOpsHandler, LogmaticHandler (token and line), FlowdockHandler (only a FlowdockFormatter), FleepHookHandler, PushoverHandler (priorities, retry and expire, sounds, one post per user), SlackHandler. The OpenSSL check cannot fail here | `Handler/LogEntriesHandler.php`, `Handler/InsightOpsHandler.php`, `Handler/LogmaticHandler.php`, `Handler/FlowdockHandler.php`, `Handler/FleepHookHandler.php`, `Handler/PushoverHandler.php`, `Handler/SlackHandler.php` | LogEntriesHandlerTest (2 of 2), InsightOpsHandlerTest (2 of 2), LogmaticHandlerTest (2 of 2), FlowdockHandlerTest (2 of 2), FleepHookHandlerTest (3 of 3), PushoverHandlerTest (8 of 8), SlackHandlerTest (6 of 6) |
| SlackRecord: the Slack payload, attachments and fields, colors, icons (URL or emoji, with PHP's `FILTER_VALIDATE_URL`, recorded from PHP 8.3 in `tests/data/filter_validate_url.json`), excluded fields | `Handler/Slack/SlackRecord.php` | SlackRecordTest (20 of 20) |
| PSR-3 compatibility: the logger as `psr_log::LoggerInterface`, every level, context replacement, any context value, an `exception` entry of any kind | `Logger.php` | PsrLogCompatTest (5 of 7, 2 `n/a`: an invalid level or a `Stringable` message cannot be passed to the Rust trait) |
| HTTP handlers: `Curl\Util::execute()` (retries of the same curl error codes; ureq errors are mapped to curl codes, the texts are ureq's), SlackWebhookHandler (JSON post), TelegramBotHandler (parse modes, cut or split long messages with balanced HTML tags, API answer checks, batches as one message). The client is a replaceable `CurlClient` | `Handler/Curl/Util.php`, `Handler/SlackWebhookHandler.php`, `Handler/TelegramBotHandler.php` | SlackWebhookHandlerTest (5 of 5), TelegramBotHandlerTest (7 of 7) |
| Syslog handlers: facility names and values, levels to syslog priorities; SyslogHandler (`openlog()` options, writes to `/dev/log` on Unix), SyslogUdpHandler (RFC 3164 and RFC 5424 headers, one datagram per line, a replaceable socket), UdpSocket (datagrams cut at the maximum length, UDP or a Unix socket for port 0, reopened after close) | `Handler/AbstractSyslogHandler.php`, `Handler/SyslogHandler.php`, `Handler/SyslogUdpHandler.php`, `Handler/SyslogUdp/UdpSocket.php` | SyslogHandlerTest (2 of 2), SyslogUdpHandlerTest (6 of 6), UdpSocketTest (6 of 6) |

`n/a` tests check PHP-only behavior: `serialize()`, Fibers, type errors
that Rust rejects at compile time, reference cycles, stream wrappers
and mocks of protected methods. The Elastica,
GelfMessage and MongoDB formatter tests are `n/a` too: they need
libraries with no Rust port.

Rust crates used for PHP libraries and extensions: `rustls` with its
default `aws-lc-rs` provider and `webpki-roots` (Mozilla's root
certificates) for `ssl://` and `tls://` sockets, the crate rustls
recommends; `ureq` (on the same rustls) for PHP's curl extension; `gethostname`, `getrandom`, `md-5`, `memory-stats` and
`sysinfo` for PHP's functions of the same purpose.

A handler's `setFormatter()` and `getFormatter()` return a `Result`: a
wrapper fails with PHP's `UnexpectedValueException` when its nested handler
takes no formatter. The per-test status is in
`parity/monolog/monolog.tsv`.
