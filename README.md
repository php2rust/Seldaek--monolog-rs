<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Seldaek--monolog-rs

## Purpose

The main purpose of php2rust is to support the migration of applications
built on PHP's Symfony framework to Rust. The long-term goal is to replace
all non-Rust code in those applications while preserving application behavior.

Dependencies are ported as separate projects to keep the code modular,
reduce complexity, and make each component easier to develop and maintain.

**These ports are migration components, not drop-in replacements for PHP
packages.** They provide building blocks for converting applications to Rust;
they are not intended to be installed in an existing PHP application as
package substitutes. Supported behavior is limited to each project's
documented scope.

An unofficial Rust port of [monolog/monolog](https://github.com/Seldaek/monolog) and of two libraries that its handlers use. The upstream revisions are recorded in `parity/packages.tsv` and `upstream.tsv`.

## Crates

| Crate | Ports | Status | Differences |
|---|---|---|---|
| [`php2rs-seldaek-monolog`](crates/monolog) | [monolog/monolog](https://github.com/Seldaek/monolog) 3.14.0 | all 125 source files; 652 tests ported, 31 `n/a` | [33](crates/monolog/docs/differences.md) |
| [`php2rs-graylog2-gelf-php`](crates/gelf) | [graylog2/gelf-php](https://github.com/bzikarsky/gelf-php) 2.0.2, behind `GelfHandler` | all source files; 89 tests ported | [6](crates/gelf/docs/differences.md) |
| [`php2rs-php-console-php-console`](crates/php-console) | [php-console/php-console](https://github.com/barbushin/php-console) 3.1.8, behind `PHPConsoleHandler` | all but the code evaluation, the Memcache and MongoDB storages and the adapter for old versions; 77 tests ported, 63 `n/a` | [12](crates/php-console/docs/differences.md) |

`old-names/` has the crates `monolog`, `graylog-gelf` and `php-console`. They only forward to the new names. No crate is published.

## Checks

There is no hosted CI. Run every gate locally, from any directory:

```sh
python scripts/port_check.py
```

It runs `cargo +nightly fmt --check` (rustfmt.toml has nightly-only options),
clippy with `-D warnings` and `--all-features`, `cargo test --workspace --all-features`,
the script tests and the sources, parity and classes checks.
It reuses `dev_check.py full`, which runs the same with
the pinned toolchain's `cargo fmt`. Every check runs even after a
failure; the failures are listed at the end.

Not affiliated with or endorsed by the Monolog project. See LICENSE and LICENSE-UPSTREAM for the MIT licenses and copyright notices.
