// SPDX-License-Identifier: Apache-2.0
//! The values that the properties are checked over: pairs made equal by construction, with each number written as a whole number or as a fraction, and a value changed at one position, in its type or its value.
//!
//! This file is a copy of `crates/mechanisms/predicate/tests/predicate/values.rs`, as that one is of this: a check's helper crosses crates only through a crate of its own, and none is made for two files. The third crate that needs it moves it under `crates/utils/`.

use proptest::collection::{btree_map, vec};
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use serde_json::{Map, Value};

/// Returns pairs of values that are equal by construction. A whole number is written on each side as `1` or as `1.0`, each side chosen on its own; all else is the same on both sides.
pub(crate) fn twins() -> impl Strategy<Value = (Value, Value)> {
    let same = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        "[a-z0-9]{0,4}".prop_map(Value::String),
        (-1.0e6f64..1.0e6).prop_map(Value::from),
    ]
    .prop_map(|value| (value.clone(), value));
    let whole = (any::<i32>(), any::<bool>(), any::<bool>()).prop_map(|(number, first, second)| {
        let written = |as_fraction: bool| {
            if as_fraction {
                Value::from(f64::from(number))
            } else {
                Value::from(number)
            }
        };
        (written(first), written(second))
    });
    prop_oneof![same, whole].prop_recursive(3, 32, 4, |inner| {
        prop_oneof![
            vec(inner.clone(), 0..4).prop_map(|pairs| {
                let (one, other): (Vec<_>, Vec<_>) = pairs.into_iter().unzip();
                (Value::Array(one), Value::Array(other))
            }),
            btree_map("[a-z]{1,3}", inner, 0..4).prop_map(|fields| {
                let one: Map<_, _> = fields
                    .iter()
                    .map(|(key, (one, _))| (key.clone(), one.clone()))
                    .collect();
                let other: Map<_, _> = fields
                    .into_iter()
                    .rev()
                    .map(|(key, (_, other))| (key, other))
                    .collect();
                (Value::Object(one), Value::Object(other))
            }),
        ]
    })
}

/// Returns `value` changed at one position, which `seed` chooses, so that it is equal to it no more: a leaf in its type or its value, a list or an object in its length or in one of its items or fields, or any of them in its type.
pub(crate) fn changed(value: &Value, seed: u64) -> Value {
    let choice = seed % 4;
    let deeper = seed / 4;
    match value {
        Value::Null => [
            Value::Bool(false),
            Value::from(0),
            Value::from(""),
            Value::Array(Vec::new()),
        ][usize::try_from(choice).unwrap()]
        .clone(),
        Value::Bool(boolean) => match choice {
            0 | 1 => Value::Bool(!boolean),
            2 => Value::from(u8::from(*boolean)),
            _ => Value::from(boolean.to_string()),
        },
        Value::Number(number) => {
            let number = number.as_f64().unwrap();
            match choice {
                0 => Value::from(number + 1.0),
                1 => Value::from(number.next_up()),
                2 => Value::from(number.to_string()),
                _ => Value::Bool(number != 0.0),
            }
        }
        Value::String(text) => match choice {
            0 | 1 => Value::from(format!("{text}~")),
            2 => text.parse::<f64>().map_or(Value::Null, Value::from),
            _ => Value::Array(vec![Value::from(text.clone())]),
        },
        Value::Array(items) => match (choice, items.len()) {
            (0, _) | (_, 0) => {
                let mut items = items.clone();
                items.push(Value::Null);
                Value::Array(items)
            }
            (3, _) => Value::Object(Map::new()),
            (_, length) => {
                let at = usize::try_from(deeper).unwrap() % length;
                let mut items = items.clone();
                items[at] = changed(&items[at], deeper / 4);
                Value::Array(items)
            }
        },
        Value::Object(fields) => match (choice, fields.len()) {
            (0, _) | (_, 0) => {
                let mut fields = fields.clone();
                fields.insert("~".to_owned(), Value::Null);
                Value::Object(fields)
            }
            (3, _) => Value::Array(Vec::new()),
            (_, length) => {
                let at = usize::try_from(deeper).unwrap() % length;
                let mut fields = fields.clone();
                let field = fields.values_mut().nth(at).unwrap();
                *field = changed(field, deeper / 4);
                Value::Object(fields)
            }
        },
    }
}
