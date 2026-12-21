// SPDX-License-Identifier: Apache-2.0
//! The values that the properties are checked over: values of every form (null, booleans, finite doubles, whole numbers of 64 bits, texts, lists and objects), nested three deep; pairs made equal by construction, with each number written as a whole number or as a fraction; pairs of two types that an equality which changes a value's type to compare it would take as equal; and a value changed at one position, in its type or its value.

use proptest::collection::{btree_map, vec};
use proptest::num::f64::{NEGATIVE, NORMAL, POSITIVE, SUBNORMAL, ZERO};
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use serde_json::{Map, Value, json};

/// Returns values of every form, nested three deep at most: null, both booleans, any finite double, any whole number of 64 bits with or without a sign, texts and keys of any characters, lists, and objects whose keys stand in no order.
pub fn values() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        (POSITIVE | NEGATIVE | NORMAL | SUBNORMAL | ZERO).prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        any::<u64>().prop_map(Value::from),
        "(?s).{0,6}".prop_map(Value::String),
    ];
    leaf.prop_recursive(3, 32, 4, |inner| {
        prop_oneof![
            vec(inner.clone(), 0..4).prop_map(Value::Array),
            vec(("(?s).{0,4}", inner), 0..4)
                .prop_map(|fields| Value::Object(fields.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

/// Returns pairs of values that are equal by construction. A whole number is written on each side as `1` or as `1.0`, each side chosen on its own, and an object's keys stand in one order on one side and in the reverse order on the other; all else is the same on both sides.
pub fn twins() -> impl Strategy<Value = (Value, Value)> {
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

/// Returns ten pairs of values of two types that an equality which changes a value's type to compare it would take as equal, and the one equality never does: a boolean and a number, a text and the value that it writes, null and a value that is false or empty, a list of one item and the item, and an empty object and an empty list.
#[must_use]
pub fn lookalikes() -> [(Value, Value); 10] {
    [
        (json!(true), json!(1)),
        (json!(false), json!(0)),
        (json!("1"), json!(1)),
        (json!(null), json!(0)),
        (json!(null), json!(false)),
        (json!(""), json!(null)),
        (json!("true"), json!(true)),
        (json!([1]), json!(1)),
        (json!({}), json!([])),
        (json!("null"), json!(null)),
    ]
}

/// Returns `value` changed at one position, which `seed` chooses: a leaf in its type or its value, a list or an object in its length or in one of its items or fields, or any of them in its type. It is equal to `value` no more where each number in `value` is less than 2^53 in size and no object in it holds `"~": null`, as in every value that [`twins`] gives: a number of 2^53 or more may lose the `1.0` that is added to it, and such an object is the same with `"~": null` added again.
#[must_use]
pub fn changed(value: &Value, seed: u64) -> Value {
    let choice = seed % 4;
    let deeper = seed / 4;
    match value {
        Value::Null => match choice {
            0 => Value::Bool(false),
            1 => Value::from(0),
            2 => Value::from(""),
            _ => Value::Array(Vec::new()),
        },
        Value::Bool(boolean) => match choice {
            0 | 1 => Value::Bool(!boolean),
            2 => Value::from(u8::from(*boolean)),
            _ => Value::from(boolean.to_string()),
        },
        Value::Number(number) => {
            let Some(number) = number.as_f64() else {
                return Value::Null;
            };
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
                let at = usize::try_from(deeper).unwrap_or(usize::MAX) % length;
                let mut items = items.clone();
                if let Some(item) = items.get_mut(at) {
                    *item = changed(item, deeper / 4);
                }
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
                let at = usize::try_from(deeper).unwrap_or(usize::MAX) % length;
                let mut fields = fields.clone();
                if let Some(field) = fields.values_mut().nth(at) {
                    *field = changed(field, deeper / 4);
                }
                Value::Object(fields)
            }
        },
    }
}
