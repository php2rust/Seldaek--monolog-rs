//! DumperTest.php at php-console/php-console 3.1.8.
//!
//! Upstream: php-console/php-console test/Test/DumperTest.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::object::{Closure, GenericObject};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use php2rs_php_console_php_console::Dumper;
use rstest::{fixture, rstest};

/// `setUp()`.
#[fixture]
fn dumper() -> Dumper {
    Dumper::default()
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn map<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    Value::Array(array)
}

fn ints(values: impl IntoIterator<Item = i64>) -> Value {
    list(values.into_iter().map(Value::Int))
}

/// `new stdClass()` with `properties`.
fn std_class(properties: Value) -> Value {
    let Value::Array(properties) = properties else {
        return Value::Null;
    };
    Value::new_object(GenericObject::new("stdClass", properties))
}

fn bytes_of(value: &Value) -> Vec<u8> {
    match value {
        Value::String(string) => string.as_bytes().to_vec(),
        _ => Vec::new(),
    }
}

#[rstest]
fn testScalarItemSizeLimit(mut dumper: Dumper) {
    dumper.item_size_limit = 5;
    let dumped_string = bytes_of(&dumper.dump(&"x".repeat(10).into()));
    assert_eq!(
        (dumped_string.len(), dumped_string.ends_with(b"...")),
        (5, true)
    );
}

#[rstest]
fn testScalarDumpSizeLimit(mut dumper: Dumper) {
    dumper.dump_size_limit = 5;
    let dumped_string = bytes_of(&dumper.dump(&"x".repeat(10).into()));
    assert_eq!(
        (dumped_string.len(), dumped_string.ends_with(b"...")),
        (5, true)
    );
}

#[rstest]
fn testItemsCountLimit(mut dumper: Dumper) {
    dumper.items_count_limit = 3;
    let source = ints([1, 2, 3, 4, 5]);
    let mut expected = PhpArray::list([1, 2, 3].map(Value::Int));
    expected.insert("...", "(displayed 3 of 5)".into());
    let expected = Value::Array(expected);
    assert_eq!(
        (
            dumper.dump(&source),
            dumper.dump(&list([list([source.clone()])]))
        ),
        (expected.clone(), list([list([expected])]))
    );
}

#[rstest]
fn testLevelLimit(mut dumper: Dumper) {
    dumper.level_limit = 2;
    let mut level4 = PhpArray::new();
    level4.insert(4, Value::Array(PhpArray::new()));
    let mut level3 = PhpArray::new();
    level3.insert(3, Value::Array(level4));
    let mut level2 = PhpArray::new();
    level2.insert(2, Value::Array(level3));
    let mut source = PhpArray::new();
    source.insert(0, Value::Int(0));
    source.insert(1, Value::Array(level2));
    source.insert(
        2,
        list([
            Value::Int(2),
            list([Value::Int(3), list([Value::Int(4), list([])])]),
        ]),
    );
    let mut first = PhpArray::new();
    first.insert(2, "(array)".into());
    let mut expected = PhpArray::new();
    expected.insert(0, Value::Int(0));
    expected.insert(1, Value::Array(first));
    expected.insert(2, list([Value::Int(2), "(array)".into()]));
    assert_eq!(dumper.dump(&Value::Array(source)), Value::Array(expected));
}

#[rstest]
fn testMixedDataLimits(mut dumper: Dumper) {
    dumper.level_limit = 3;
    dumper.items_count_limit = 3;
    dumper.item_size_limit = 5;
    let mut array = PhpArray::new();
    array.insert("scalar", Value::Int(234_567));
    array.insert("obj", std_class(map([])));
    array.insert(3, ints([33]));
    array.insert(4, Value::Int(4));
    array.insert(5, Value::Int(5));
    let source = std_class(map([
        ("null", Value::Null),
        ("scalar", Value::Int(123_456)),
        (
            "obj",
            std_class(map([
                ("sca", Value::Int(345_678)),
                ("arr", list([list([])])),
            ])),
        ),
        ("array", Value::Array(array)),
    ]));
    let expected = map([(
        ":stdClass",
        map([
            ("null", Value::Null),
            ("scalar", "12...".into()),
            (
                "obj:stdClass",
                map([("sca", "34...".into()), ("arr", list(["(array)".into()]))]),
            ),
            ("...", "(displayed 3 of 4)".into()),
        ]),
    )]);
    assert_eq!(dumper.dump(&source), expected);
}

#[rstest]
fn testDumpBinaryData(mut dumper: Dumper) {
    // sha1(123, true)
    let binary_data: Vec<u8> = (0..20)
        .map(|i| {
            u8::from_str_radix(
                &"40bd001563085fc35165329ea1ff5c5ecbdbbeef"[i * 2..i * 2 + 2],
                16,
            )
            .unwrap()
        })
        .collect();
    let full = dumper.dump(&Value::String(binary_data.clone().into()));
    dumper.item_size_limit = 10;
    let mut cut = binary_data[..7].to_vec();
    cut.extend_from_slice(b"...");
    assert_eq!(
        (
            full,
            dumper.dump(&Value::String(binary_data.clone().into()))
        ),
        (Value::String(binary_data.into()), Value::String(cut.into()))
    );
}

#[rstest]
fn testObjectProtectedPrivateProperties(dumper: Dumper) {
    let draft = Value::new_object(GenericObject::new(
        "PhpConsole\\Test\\DumperDraftClass",
        match map([
            ("public", Value::Int(321)),
            ("protected", Value::Int(123)),
            ("private", Value::Int(234)),
        ]) {
            Value::Array(properties) => properties,
            _ => PhpArray::new(),
        },
    ));
    assert_eq!(
        dumper.dump(&draft),
        map([(
            ":PhpConsole\\Test\\DumperDraftClass",
            map([
                ("public", Value::Int(321)),
                ("protected", Value::Int(123)),
                ("private", Value::Int(234)),
            ])
        )])
    );
}

/// A `stdClass` whose `obj` property is itself.
#[derive(Debug, Default)]
struct SelfReferencing {
    me: OnceLock<Value>,
}

impl PhpObject for SelfReferencing {
    fn class(&self) -> &'static str {
        "stdClass"
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("obj", self.me.get().cloned().unwrap_or_default());
        properties
    }
}

#[rstest]
fn testObjectsRecursion(dumper: Dumper) {
    let object = Arc::new(SelfReferencing::default());
    let value = Value::Object(object.clone());
    object.me.set(value.clone()).unwrap();
    assert_eq!(
        dumper.dump(&value),
        map([(":stdClass", map([("obj:stdClass", "*RECURSION*".into())]))])
    );
}

#[rstest]
fn testFunctionDump(dumper: Dumper) {
    let function = Closure::object(|_| Value::Null);
    assert_eq!(
        (
            dumper.dump(&function),
            dumper.dump(&list([function.clone()]))
        ),
        (
            Value::from("(callback function)"),
            list(["(callback function)".into()])
        )
    );
}

/// `DumperDraftClass` with its methods.
#[derive(Debug)]
struct DumperDraftClass;

impl PhpObject for DumperDraftClass {
    fn class(&self) -> &'static str {
        "PhpConsole\\Test\\DumperDraftClass"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["publicMethod".to_owned(), "staticMethod".to_owned()]
    }
}

/// The object half of `testCallbacksDump()`: a `[$class, 'method']`
/// callback by class name needs PHP's class table.
#[rstest]
fn callbacks_dump_of_an_object(dumper: Dumper) {
    let object = Value::new_object(DumperDraftClass);
    let source = list([list([object, "publicMethod".into()])]);
    assert_eq!(
        dumper.dump(&source),
        list(["(callback PhpConsole\\Test\\DumperDraftClass::publicMethod)".into()])
    );
}

#[rstest]
fn testDumpSizeLimit(mut dumper: Dumper) {
    dumper.dump_size_limit = 50;
    let mut source = PhpArray::new();
    source.insert(0, Value::Int(1));
    source.insert(2, ints([21, 22]));
    source.insert(3, ints([33]));
    source.insert(4, Value::Int(4));
    source.insert(5, Value::Int(5));
    let mut two = PhpArray::list([Value::Int(21)]);
    two.insert("...", "(displayed 1 of 2)".into());
    let mut expected = PhpArray::new();
    expected.insert(0, Value::Int(1));
    expected.insert(2, Value::Array(two));
    expected.insert(3, ints([33]));
    expected.insert(4, Value::Int(4));
    expected.insert(5, Value::Int(5));
    assert_eq!(dumper.dump(&Value::Array(source)), Value::Array(expected));
}
