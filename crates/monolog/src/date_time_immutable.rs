//! `Monolog\DateTimeImmutable`: the old name of
//! [`JsonSerializableDateTimeImmutable`], kept as a deprecated alias.
//!
//! Upstream: monolog/monolog src/Monolog/DateTimeImmutable.php

use crate::JsonSerializableDateTimeImmutable;

/// `class_alias(JsonSerializableDateTimeImmutable::class,
/// 'Monolog\DateTimeImmutable')`.
#[deprecated(note = "Use JsonSerializableDateTimeImmutable instead.")]
pub type DateTimeImmutable = JsonSerializableDateTimeImmutable;
