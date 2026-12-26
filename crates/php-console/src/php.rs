//! The PHP functions that the library calls on values: `strlen()` of a
//! scalar, `substr()`, `var_export()` of a scalar, `spl_object_hash()`
//! and `is_callable()` of an array.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpString, Value, numeric, ops};

/// `(string) $value` of a scalar or null; other values give `""`.
pub fn text(value: &Value) -> PhpString {
    match value {
        Value::String(string) => string.clone(),
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) => {
            ops::to_string(value).unwrap_or_default()
        }
        _ => PhpString::default(),
    }
}

/// `strlen($value)` of a scalar or null.
pub fn strlen(value: &Value) -> i64 {
    len(text(value).as_bytes().len())
}

/// A byte count as PHP's int.
pub fn len(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// `strlen()` of an array key.
pub fn key_len(key: &Key) -> i64 {
    len(key.bytes().len())
}

/// `substr($string, 0, $length)`: a negative length leaves that many bytes
/// off the end.
pub fn substr_start(bytes: &[u8], length: i64) -> Vec<u8> {
    let total = len(bytes.len());
    let end = if length < 0 {
        (total + length).max(0)
    } else {
        length.min(total)
    };
    bytes[..usize::try_from(end).unwrap_or(0)].to_vec()
}

/// `var_export($value, true)` of a scalar or null.
pub fn var_export(value: &Value) -> Vec<u8> {
    match value {
        Value::Null => b"NULL".to_vec(),
        Value::Bool(true) => b"true".to_vec(),
        Value::Bool(false) => b"false".to_vec(),
        Value::Int(int) => int.to_string().into_bytes(),
        Value::Float(float) => numeric::var_export_float(*float).into_bytes(),
        Value::String(string) => {
            let mut out = vec![b'\''];
            for &byte in string.as_bytes() {
                match byte {
                    b'\'' | b'\\' => out.extend_from_slice(&[b'\\', byte]),
                    0 => out.extend_from_slice(b"' . \"\\0\" . '"),
                    _ => out.push(byte),
                }
            }
            out.push(b'\'');
            out
        }
        _ => Vec::new(),
    }
}

/// `spl_object_hash($object)`: the object's identity.
pub fn object_id(object: &Object) -> usize {
    (&raw const **object).cast::<()>() as usize
}

/// `is_callable($array)` for a `[$object, 'method']` pair. A class name
/// in place of the object cannot be checked here (there is no class
/// table), so it is not callable.
pub fn callable_pair(array: &PhpArray) -> Option<(String, String)> {
    if array.len() != 2 {
        return None;
    }
    let (Some(Value::Object(object)), Some(Value::String(method))) =
        (array.get(&Key::from(0)), array.get(&Key::from(1)))
    else {
        return None;
    };
    let method = method.to_string_lossy().into_owned();
    object
        .methods()
        .iter()
        .any(|name| name.eq_ignore_ascii_case(&method))
        .then(|| (object.class().to_owned(), method))
}

/// Whether `value` is a `\Closure`.
pub fn is_closure(value: &Value) -> bool {
    matches!(value, Value::Object(object) if object.class() == "Closure")
}
