# Seldaek--monolog-rs

<a href="https://www.php2rust.io/"><img src="php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://www.php2rust.io/) · [All projects](https://github.com/php2rust)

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

An unofficial partial Rust port of [monolog/monolog](https://github.com/Seldaek/monolog). The upstream revisions are recorded in `parity/packages.tsv`; the current scope is in the [crate README](crates/monolog/README.md).

`crates/gelf` (`graylog-gelf`) ports [graylog2/gelf-php](https://github.com/bzikarsky/gelf-php), the GELF library behind GelfHandler; its scope is in [its README](crates/gelf/README.md).

`crates/php-console` ports [php-console/php-console](https://github.com/barbushin/php-console), the library behind PHPConsoleHandler; its scope is in [its README](crates/php-console/README.md).

## Checks

There is no hosted CI. Run every gate locally, from any directory:

```sh
python scripts/port_check.py
```

It runs `cargo +nightly fmt --check` (rustfmt.toml has nightly-only options),
clippy with `-D warnings` (the workspace has no optional features, so
this covers `--all-features`), `cargo test --workspace --all-features`,
the script tests and the sources, parity and classes checks.
It reuses `dev_check.py full`, which runs the same with
the pinned toolchain's `cargo fmt`. Every check runs even after a
failure; the failures are listed at the end.

Not affiliated with or endorsed by the Monolog project. See LICENSE and LICENSE-UPSTREAM for the MIT licenses and copyright notices.
