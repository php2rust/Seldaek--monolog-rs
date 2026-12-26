//! The `FormatterInterface` methods of the `JsonFormatter` subclasses.
//!
//! Upstream: monolog/monolog src/Monolog/Formatter/JsonFormatter.php

/// Implements `FormatterInterface` for a `JsonFormatter` subclass that
/// implements `JsonRecord`.
macro_rules! json_subclass {
    ($name:ident) => {
        impl $crate::formatter::FormatterInterface for $name {
            fn format(
                &self,
                record: &$crate::LogRecord,
            ) -> Result<
                php2rs_compatibility_tools::value::Value,
                php2rs_compatibility_tools::value::Thrown,
            > {
                let append_newline = self.json.is_appending_newlines();
                super::json_formatter::format_with(self, record, append_newline)
                    .map(php2rs_compatibility_tools::value::Value::from)
            }

            fn format_batch(
                &self,
                records: &[$crate::LogRecord],
            ) -> Result<
                php2rs_compatibility_tools::value::Value,
                php2rs_compatibility_tools::value::Thrown,
            > {
                super::json_formatter::format_batch_with(self, records)
                    .map(php2rs_compatibility_tools::value::Value::from)
            }
        }
    };
}

pub(super) use json_subclass;
