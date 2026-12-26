//! `ScalarFormatter`: each record field as a scalar, with arrays and
//! objects as JSON.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/ScalarFormatter.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::{FormatterInterface, NormalizerFormatter};
use crate::LogRecord;

/// `ScalarFormatter`: the record as an array of scalars (and `null`).
/// What normalizes to an array is JSON.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScalarFormatter {
    normalizer: NormalizerFormatter,
}

impl ScalarFormatter {
    /// The normalizer settings (`NormalizerFormatter`'s methods).
    pub const fn normalizer_mut(&mut self) -> &mut NormalizerFormatter {
        &mut self.normalizer
    }

    /// `toScalar($value)`.
    fn to_scalar(&self, value: &Value) -> Result<Value, Thrown> {
        let normalized = self.normalizer.normalize_value(value)?;
        if matches!(normalized, Value::Array(_)) {
            return self.normalizer.to_json(&normalized, true).map(Value::from);
        }
        Ok(normalized)
    }
}

impl FormatterInterface for ScalarFormatter {
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }

    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        let mut result = PhpArray::new();
        for (key, value) in record.to_array().iter() {
            result.insert(key.clone(), self.to_scalar(value)?);
        }
        result.insert("level", self.normalizer.level_field(record.level).into());
        Ok(Value::Array(result))
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut formatted = PhpArray::new();
        for (index, record) in (0_i64..).zip(records) {
            formatted.insert(index, self.format(record)?);
        }
        Ok(Value::Array(formatted))
    }
}
