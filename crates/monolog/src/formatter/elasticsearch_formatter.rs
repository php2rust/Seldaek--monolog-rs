//! `ElasticsearchFormatter`: records as Elasticsearch documents.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/ElasticsearchFormatter.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::{FormatterInterface, NormalizerFormatter};
use crate::LogRecord;

/// `DateTimeInterface::ATOM`.
const ATOM: &str = "Y-m-d\\TH:i:sP";

/// `ElasticsearchFormatter`: the normalized record with its index and
/// type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElasticsearchFormatter {
    normalizer: NormalizerFormatter,
    index: String,
    kind: String,
}

impl ElasticsearchFormatter {
    /// `new ElasticsearchFormatter($index, $type)`.
    pub fn new(index: &str, kind: &str) -> Self {
        Self {
            // Elasticsearch requires an ISO 8601 format date with optional millisecond precision.
            normalizer: NormalizerFormatter::new(Some(ATOM)),
            index: index.to_owned(),
            kind: kind.to_owned(),
        }
    }

    /// The normalizer settings (`NormalizerFormatter`'s methods).
    pub const fn normalizer_mut(&mut self) -> &mut NormalizerFormatter {
        &mut self.normalizer
    }

    /// `getIndex()`.
    pub fn get_index(&self) -> &str {
        &self.index
    }

    /// `getType()`.
    pub fn get_type(&self) -> &str {
        &self.kind
    }

    /// `format($record)`: the document.
    pub fn format_document(&self, record: &LogRecord) -> Result<PhpArray, Thrown> {
        let record = self.normalizer.normalize_record(record)?;
        Ok(self.get_document(record))
    }

    /// `getDocument($record)`: adds `_index` and `_type`.
    fn get_document(&self, mut record: PhpArray) -> PhpArray {
        record.insert("_index", self.index.as_str().into());
        record.insert("_type", self.kind.as_str().into());
        record
    }
}

impl FormatterInterface for ElasticsearchFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_document(record).map(Value::Array)
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut formatted = PhpArray::new();
        for (index, record) in (0_i64..).zip(records) {
            formatted.insert(index, self.format(record)?);
        }
        Ok(Value::Array(formatted))
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
