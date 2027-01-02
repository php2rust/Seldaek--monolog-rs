//! `ElasticaFormatter`: records as Elastica documents.
//!
//! PHP makes an `Elastica\Document` of the ruflin/elastica library. Here
//! it is an [`ElasticaDocument`]: a PHP object with the same data and
//! index, which `ElasticaHandler` gives to its client.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/ElasticaFormatter.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use super::{FormatterInterface, NormalizerFormatter};
use crate::LogRecord;

/// An `Elastica\Document`: the data of a document and its index.
#[derive(Debug, Clone, PartialEq)]
pub struct ElasticaDocument {
    data: PhpArray,
    index: String,
}

impl ElasticaDocument {
    /// `new Document()`, `setData($data)` and `setIndex($index)`.
    pub fn new(data: PhpArray, index: &str) -> Self {
        Self {
            data,
            index: index.to_owned(),
        }
    }

    /// `getData()`.
    pub const fn get_data(&self) -> &PhpArray {
        &self.data
    }

    /// `getIndex()`.
    pub fn get_index(&self) -> &str {
        &self.index
    }

    /// The document as a PHP value.
    pub fn object(self) -> Value {
        Value::new_object(self)
    }

    /// The document a PHP value holds, if it is one.
    pub fn of(value: &Value) -> Option<&Self> {
        match value {
            Value::Object(object) => object.downcast_ref::<Self>(),
            _ => None,
        }
    }
}

impl PhpObject for ElasticaDocument {
    fn class(&self) -> &'static str {
        "Elastica\\Document"
    }

    /// The public properties: a document has none.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["getData".to_owned(), "getIndex".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let _ = arguments;
        if name.eq_ignore_ascii_case("getData") {
            return Some(Ok(Value::Array(self.data.clone())));
        }
        if name.eq_ignore_ascii_case("getIndex") {
            return Some(Ok(self.index.as_str().into()));
        }
        None
    }
}

/// `ElasticaFormatter`: records as Elastica documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElasticaFormatter {
    normalizer: NormalizerFormatter,
    index: String,
    kind: Option<String>,
}

impl ElasticaFormatter {
    /// `new ElasticaFormatter($index, $type)`; the type has no effect
    /// since Elastica 7.
    pub fn new(index: &str, kind: Option<&str>) -> Self {
        Self {
            // elasticsearch requires a ISO 8601 format date with optional millisecond precision.
            normalizer: NormalizerFormatter::new(Some("Y-m-d\\TH:i:s.uP")),
            index: index.to_owned(),
            kind: kind.map(str::to_owned),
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

    /// `getType()`, deprecated since Elastica 7.
    pub fn get_type(&self) -> Option<&str> {
        self.kind.as_deref()
    }

    /// `format($record)`: the document.
    pub fn format_document(&self, record: &LogRecord) -> Result<ElasticaDocument, Thrown> {
        let record = self.normalizer.normalize_record(record)?;
        Ok(self.get_document(record))
    }

    /// `getDocument($record)`: converts a log message into an Elastica
    /// document.
    fn get_document(&self, record: PhpArray) -> ElasticaDocument {
        ElasticaDocument::new(record, &self.index)
    }
}

impl FormatterInterface for ElasticaFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_document(record).map(ElasticaDocument::object)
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
