//! `ClosureContextProcessor`: a context that is one closure is replaced by
//! what the closure returns, so that an expensive context is built only
//! when a handler takes the record.
//!
//! Upstream: monolog/monolog src/Monolog/Processor/ClosureContextProcessor.php

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::ProcessorInterface;
use crate::LogRecord;
use crate::throwable::ThrowableObject;

/// `new ClosureContextProcessor()`: a context that is one closure is replaced
/// by what the closure returns, so that an expensive context is built only when
/// a handler takes the record.
#[derive(Debug, Default, Clone, Copy)]
pub struct ClosureContextProcessor;

impl ProcessorInterface for ClosureContextProcessor {
    fn process(&self, record: LogRecord) -> Result<LogRecord, Thrown> {
        if record.context.len() != 1 {
            return Ok(record);
        }
        let Some(result) = record.context.get(&Key::Int(0)).and_then(call_closure) else {
            return Ok(record);
        };
        let context = match result {
            Ok(Value::Array(array)) => array,
            Ok(value) => PhpArray::list([value]),
            Err(e) => {
                let mut context = PhpArray::new();
                context.insert(
                    "error_on_context_generation",
                    Value::String(e.message.clone()),
                );
                context.insert("exception", ThrowableObject::new(e).object());
                context
            }
        };
        Ok(LogRecord { context, ..record })
    }
}

/// `$value()` when `$value instanceof \Closure`: a [`Closure`], or another
/// object of class `Closure`, which is called through its `__invoke`
/// method.
fn call_closure(value: &Value) -> Option<Result<Value, Thrown>> {
    let object = value.as_object()?;
    if let Some(closure) = object.downcast_ref::<Closure>() {
        return Some(closure.call(&[]));
    }
    if !object.class().eq_ignore_ascii_case(Closure::CLASS) {
        return None;
    }
    object.call_method("__invoke", &[])
}
