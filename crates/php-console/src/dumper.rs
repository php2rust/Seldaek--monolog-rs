//! `PhpConsole\Dumper`: converts any type of variable to a string or an
//! array, with limits on depth, item count, item size and total size.
//!
//! PHP walks the nested arrays and objects breadth first, through a queue
//! of references; here the queue holds paths into the result.
//!
//! Upstream: php-console/php-console src/PhpConsole/Dumper.php

use std::collections::VecDeque;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::php::{callable_pair, is_closure, key_len, len, object_id, strlen, substr_start, text};

/// `Dumper`: converts any type of variable to a string or an array, with limits
/// on depth, item count, item size and total size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dumper {
    /// `levelLimit`: maximum dumped vars array or object nested dump level.
    pub level_limit: i64,
    /// `itemsCountLimit`: maximum dumped var same level array items or
    /// object properties number.
    pub items_count_limit: i64,
    /// `itemSizeLimit`: maximum length of any string or dumped array item.
    pub item_size_limit: i64,
    /// `dumpSizeLimit`: maximum approximate size of dumped vars result
    /// formatted in JSON.
    pub dump_size_limit: i64,
    /// `detectCallbacks`: convert callback items to `(callback
    /// SomeClass::someMethod)` strings.
    pub detect_callbacks: bool,
}

impl Default for Dumper {
    fn default() -> Self {
        Self::new(5, 100, 50000, 500_000)
    }
}

/// The walk's state: PHP's static variables of `dumpVarData()`.
struct Walk {
    size_left: i64,
    objects_hashes: Vec<usize>,
    /// The original value, the path of its placeholder, and its level.
    queue: VecDeque<(Value, Vec<Key>, i64)>,
}

impl Dumper {
    /// `new Dumper($levelLimit, $itemsCountLimit, $itemSizeLimit,
    /// $dumpSizeLimit)`.
    pub const fn new(
        level_limit: i64,
        items_count_limit: i64,
        item_size_limit: i64,
        dump_size_limit: i64,
    ) -> Self {
        Self {
            level_limit,
            items_count_limit,
            item_size_limit,
            dump_size_limit,
            detect_callbacks: true,
        }
    }

    /// `dump($var)`.
    pub fn dump(&self, var: &Value) -> Value {
        let mut walk = Walk {
            size_left: 0,
            objects_hashes: Vec::new(),
            queue: VecDeque::new(),
        };
        self.dump_root(var, self.level_limit, &mut walk)
    }

    /// `dumpVarData($data, $levelLimit, true)`.
    fn dump_root(&self, data: &Value, level_limit: i64, walk: &mut Walk) -> Value {
        walk.size_left = if self.dump_size_limit == 0 {
            999_999_999
        } else {
            self.dump_size_limit
        };
        match data {
            Value::Object(_) if is_closure(data) => "(callback function)".into(),
            Value::Object(_) => {
                let mut wrapped = PhpArray::new();
                wrapped.insert("", data.clone());
                self.dump_root(&Value::Array(wrapped), level_limit + 1, walk)
            }
            Value::Array(array) => {
                let mut result = self.dump_array(array, level_limit, &[], walk);
                loop {
                    if let Some((orig_data, path, level)) = walk.queue.pop_front() {
                        let placeholder = get_path(&result, &path);
                        walk.size_left += strlen(&placeholder);
                        if placeholder != Value::from("*RECURSION*") {
                            let dumped = self.dump_nested(&orig_data, level - 1, &path, walk);
                            set_path(&mut result, &path, dumped);
                        }
                    }
                    if walk.queue.is_empty() || walk.size_left < 0 {
                        break;
                    }
                }
                result
            }
            _ => self.dump_scalar(data, walk),
        }
    }

    /// `dumpVarData($data, $levelLimit, false)` for a queued array or
    /// object.
    fn dump_nested(&self, data: &Value, level_limit: i64, path: &[Key], walk: &mut Walk) -> Value {
        match data {
            Value::Object(_) if is_closure(data) => "(callback function)".into(),
            Value::Object(object) => {
                walk.objects_hashes.push(object_id(object));
                self.dump_array(&object.properties(), level_limit, path, walk)
            }
            Value::Array(array) => self.dump_array(array, level_limit, path, walk),
            _ => self.dump_scalar(data, walk),
        }
    }

    /// The array part of `dumpVarData()`: the items of this level, with
    /// placeholders for nested arrays and objects, which are queued.
    fn dump_array(
        &self,
        data: &PhpArray,
        level_limit: i64,
        path: &[Key],
        walk: &mut Walk,
    ) -> Value {
        if self.detect_callbacks
            && let Some((class, method)) = callable_pair(data)
        {
            let callback = format!("(callback {class}::{method})");
            walk.size_left -= len(callback.len()) + 4;
            return callback.into();
        }
        let mut i = 0;
        let mut data_array = PhpArray::new();
        for (k, v) in data.iter() {
            if (self.items_count_limit != 0 && i >= self.items_count_limit) || walk.size_left <= 0 {
                break;
            }
            let (key, value) = match v {
                Value::Array(_) | Value::Object(_) => {
                    let (key, placeholder) = match v {
                        Value::Object(object) if !is_closure(v) => {
                            let mut key = k.bytes().into_owned();
                            key.push(b':');
                            key.extend_from_slice(object.class().as_bytes());
                            let hash = object_id(object);
                            let placeholder = if walk.objects_hashes.contains(&hash) {
                                "*RECURSION*"
                            } else {
                                walk.objects_hashes.push(hash);
                                "(object)"
                            };
                            (Key::from(PhpString::from(key)), placeholder)
                        }
                        _ => (k.clone(), "(array)"),
                    };
                    if level_limit > 1 {
                        let mut item_path = path.to_vec();
                        item_path.push(key.clone());
                        walk.queue.push_back((v.clone(), item_path, level_limit));
                    }
                    walk.size_left -= key_len(&key) + len(placeholder.len()) + 8;
                    (key, Value::from(placeholder))
                }
                _ => {
                    walk.size_left -= key_len(k) + 4;
                    (k.clone(), self.dump_scalar(v, walk))
                }
            };
            data_array.insert(key, value);
            i += 1;
        }
        let count = len(data.len());
        if i != count {
            data_array.insert("...", format!("(displayed {i} of {count})").into());
        }
        Value::Array(data_array)
    }

    /// The scalar or resource part of `dumpVarData()`.
    fn dump_scalar(&self, data: &Value, walk: &mut Walk) -> Value {
        if let Value::Resource(resource) = data {
            let dumped = format!(
                "(resource id #{} {})",
                resource.id(),
                resource.resource_type()
            );
            walk.size_left -= len(dumped.len());
            return dumped.into();
        }
        let mut data = data.clone();
        if strlen(&data) > self.item_size_limit {
            let mut cut = substr_start(text(&data).as_bytes(), self.item_size_limit - 3);
            cut.extend_from_slice(b"...");
            data = Value::String(cut.into());
        }
        if strlen(&data) > walk.size_left {
            let mut cut = substr_start(text(&data).as_bytes(), walk.size_left - 3);
            cut.extend_from_slice(b"...");
            data = Value::String(cut.into());
        }
        walk.size_left -= strlen(&data);
        data
    }
}

/// The value at `path` in `root`.
fn get_path(root: &Value, path: &[Key]) -> Value {
    let mut current = root;
    for key in path {
        match current {
            Value::Array(array) => match array.get(key) {
                Some(value) => current = value,
                None => return Value::Null,
            },
            _ => return Value::Null,
        }
    }
    current.clone()
}

/// Replaces the value at `path` in `root`.
fn set_path(root: &mut Value, path: &[Key], value: Value) {
    let Some((last, parents)) = path.split_last() else {
        *root = value;
        return;
    };
    let mut current = root;
    for key in parents {
        match current {
            Value::Array(array) => match array.get_mut(key) {
                Some(next) => current = next,
                None => return,
            },
            _ => return,
        }
    }
    if let Value::Array(array) = current {
        array.insert(last.clone(), value);
    }
}
