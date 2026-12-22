// SPDX-License-Identifier: Apache-2.0
//! The library's one reader of a configuration: it reads what `serde_json` reads, and where it refuses one, its violation says where and what, and never the value.

use std::collections::BTreeMap;

use json_strategies::values;
use kinegraph_sdk::{Effect, Failed, Job, effect};
use proptest::collection::{btree_map, vec};
use proptest::option;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::test_runner::TestRunner;
use proptest::{prop_assert, prop_assert_eq};
use runs::Pointer;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::handed::handed;
use crate::shop::{Refund, order, ready};

/// A shelf: a count, items in a list, and items by their names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Shelf {
    /// How many items the shelf counts.
    count: u32,
    /// The items, in order.
    items: Vec<Item>,
    /// The items, by their names.
    by: BTreeMap<String, Item>,
}

/// An item on a shelf, which may hold another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Item {
    /// The item's label.
    label: String,
    /// How many of it there are.
    count: u32,
    /// The item inside it, where there is one.
    inner: Option<Box<Item>>,
    /// The item's shape.
    shape: Shape,
}

/// The shape of an item: a variant of no value, of one, and of fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
enum Shape {
    /// Flat.
    Flat,
    /// Round, of a diameter.
    Round(u32),
    /// Boxed, of a width and a height.
    Boxed {
        /// The width.
        width: u32,
        /// The height.
        height: u32,
    },
}

/// Returns shapes of every variant.
fn shapes() -> impl Strategy<Value = Shape> {
    prop_oneof![
        Just(Shape::Flat),
        any::<u32>().prop_map(Shape::Round),
        (any::<u32>(), any::<u32>()).prop_map(|(width, height)| Shape::Boxed { width, height }),
    ]
}

/// Returns a kind that gives back what it is given, of the type `C`.
fn echo<C>(example: C) -> Effect<C, C>
where
    C: Clone + Serialize + DeserializeOwned + JsonSchema + Send + Sync + 'static,
{
    let handler = |_job: Job, given: C| async move { Ok::<C, Failed>(given) };
    effect("shop.echo@1", "Give back what is given.", handler).example(example.clone(), example)
}

/// Returns what an attempt of a kind settles with, for the configuration given.
fn settled<C>(kind: &Effect<C, C>, config: &Value) -> Value
where
    C: Clone + Serialize + DeserializeOwned + JsonSchema + Send + Sync + 'static,
{
    serde_json::to_value(ready(kind.attempt(&handed("shop.echo@1", config, &[]), None)).unwrap())
        .unwrap()
}

/// Returns items, nested two deep, with labels and counts of any value.
fn items() -> impl Strategy<Value = Item> {
    let leaf = ("[a-z]{0,4}", any::<u32>(), shapes()).prop_map(|(label, count, shape)| Item {
        label,
        count,
        inner: None,
        shape,
    });
    leaf.prop_recursive(2, 4, 1, |inner| {
        ("[a-z]{0,4}", any::<u32>(), option::of(inner), shapes()).prop_map(
            |(label, count, inner, shape)| Item {
                label,
                count,
                inner: inner.map(Box::new),
                shape,
            },
        )
    })
}

/// Returns shelves whose names hold the characters that a pointer escapes.
fn shelves() -> impl Strategy<Value = Shelf> {
    (
        any::<u32>(),
        vec(items(), 0..3),
        btree_map("[a-z/~]{0,3}", items(), 0..3),
    )
        .prop_map(|(count, items, by)| Shelf { count, items, by })
}

/// What stands at a position of a shelf: the shelf itself, or an item.
#[derive(Clone, Copy)]
enum Standing {
    /// The shelf, at the whole.
    Shelf,
    /// An item.
    Item,
}

/// Returns each position of a shelf, as JSON writes it, at which a count or an item stands, with what a violation there expects.
fn positions(
    value: &Value,
    at: &Pointer,
    standing: Standing,
    found: &mut Vec<(Pointer, &'static str)>,
) {
    if let Standing::Item = standing {
        found.push((at.clone(), "struct Item"));
    }
    let Value::Object(members) = value else {
        return;
    };
    for (key, member) in members {
        let inside = at.key(key);
        match key.as_str() {
            "count" => found.push((inside, "u32")),
            "items" => {
                for (index, each) in member.as_array().into_iter().flatten().enumerate() {
                    positions(each, &inside.index(index), Standing::Item, found);
                }
            }
            "by" => {
                for (name, each) in member.as_object().into_iter().flatten() {
                    positions(each, &inside.key(name), Standing::Item, found);
                }
            }
            "inner" if !member.is_null() => positions(member, &inside, Standing::Item, found),
            _ => {}
        }
    }
}

/// Returns each text of a JSON value, each key of an object among them.
fn texts(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(items) => items.iter().flat_map(texts).collect(),
        Value::Object(members) => members
            .iter()
            .flat_map(|(key, member)| std::iter::once(key.clone()).chain(texts(member)))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) => Vec::new(),
    }
}

/// A violation's position is where the fault was planted, and no text of it holds the value that was planted.
///
/// Scenario: 256 generated shelves, whose names hold `/` and `~`, each with a long text planted at one of its positions that holds a count or an item, at any depth, in a list or under a name.
///
/// Expected behavior:
/// - the attempt fails with `config.violated`, at the position planted, expecting `u32` or `struct Item`, and finding a string;
/// - no text of the failure, its message among them, holds the planted text.
#[test]
fn a_violation_is_where_the_fault_was_planted_and_holds_no_value() {
    let kind = echo(Shelf {
        count: 0,
        items: Vec::new(),
        by: BTreeMap::new(),
    });
    let planted = (shelves(), "[A-Z]{16,24}", any::<proptest::sample::Index>());
    TestRunner::default()
        .run(&planted, |(shelf, text, chosen)| {
            let mut config = serde_json::to_value(&shelf).unwrap();
            let mut found = Vec::new();
            positions(&config, &Pointer::root(), Standing::Shelf, &mut found);
            let (at, expected) = chosen.get(&found).clone();
            *config.pointer_mut(at.as_str()).unwrap() = Value::String(text.clone());

            let failure = settled(&kind, &config)["failure"].clone();

            prop_assert_eq!(&failure["type"], "config.violated");
            prop_assert_eq!(
                &failure["details"],
                &json!({"at": at.as_str(), "expected": expected, "found": "string"})
            );
            prop_assert!(!texts(&failure).iter().any(|said| said.contains(&text)));
            Ok(())
        })
        .unwrap();
}

/// Returns configurations of the example kind: each field of any value, or one of its own type, or left out, and at times a field more.
fn refunds() -> impl Strategy<Value = Value> {
    let field = |own: proptest::strategy::BoxedStrategy<Value>| {
        option::of(prop_oneof![values(), own.clone(), own])
    };
    (
        field("[a-z0-9]{0,4}".prop_map(Value::String).boxed()),
        field(any::<u32>().prop_map(Value::from).boxed()),
        field("[a-z ]{0,4}".prop_map(Value::String).boxed()),
        option::weighted(0.2, values()),
    )
        .prop_map(|(order_id, cents, note, more)| {
            let mut config = Map::new();
            for (name, value) in [
                ("order_id", order_id),
                ("cents", cents),
                ("note", note),
                ("more", more),
            ] {
                if let Some(value) = value {
                    config.insert(name.to_owned(), value);
                }
            }
            Value::Object(config)
        })
}

/// What a box takes: its size, of two numbers exactly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Carton {
    /// The width and the height.
    size: [u32; 2],
}

/// Returns configurations of a box: a size of none to three numbers.
fn sizes() -> impl Strategy<Value = Value> {
    vec(any::<u32>(), 0..=3).prop_map(|size| json!({"size": size}))
}

/// What a kind is given, for the type that it takes.
#[derive(Clone, Copy, Debug)]
enum Takes {
    /// The example kind's configuration.
    Refund,
    /// A shelf.
    Shelf,
    /// A box.
    Carton,
}

/// What `serde_json` reads into a type, the library's reader reads the same, and what `serde_json` refuses, it refuses.
///
/// Scenario: 256 generated configurations of the example kind, each field of any JSON value, of its own type, or left out, with a field more at times; generated shelves; and boxes whose size of two numbers is given none to three; each given to a kind that gives back what it is given.
///
/// Expected behavior:
/// - where `serde_json` reads the configuration into the type, the attempt's result is what it read;
/// - where it refuses it, the attempt fails with `config.violated`.
#[test]
fn what_serde_json_reads_the_library_reads_the_same() {
    let refund = echo(order());
    let shelf = echo(Shelf {
        count: 0,
        items: Vec::new(),
        by: BTreeMap::new(),
    });
    let carton = echo(Carton { size: [1, 1] });
    let given = prop_oneof![
        refunds().prop_map(|config| (Takes::Refund, config)),
        shelves().prop_map(|shelf| (Takes::Shelf, serde_json::to_value(shelf).unwrap())),
        sizes().prop_map(|config| (Takes::Carton, config)),
    ];
    TestRunner::default()
        .run(&given, |(takes, config)| {
            let (body, read) = match takes {
                Takes::Refund => (
                    settled(&refund, &config),
                    serde_json::from_value::<Refund>(config.clone())
                        .map(|read| serde_json::to_value(read).unwrap()),
                ),
                Takes::Shelf => (
                    settled(&shelf, &config),
                    serde_json::from_value::<Shelf>(config.clone())
                        .map(|read| serde_json::to_value(read).unwrap()),
                ),
                Takes::Carton => (
                    settled(&carton, &config),
                    serde_json::from_value::<Carton>(config.clone())
                        .map(|read| serde_json::to_value(read).unwrap()),
                ),
            };

            if let Ok(read) = read {
                prop_assert_eq!(&body["result"], &read);
            } else {
                prop_assert_eq!(&body["failure"]["type"], "config.violated");
            }
            Ok(())
        })
        .unwrap();
}

/// A code, which its own reader reads from a text that opens with `c-`, and refuses with the text in its message.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
struct Code(String);

impl<'de> Deserialize<'de> for Code {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        if text.starts_with("c-") {
            Ok(Self(text))
        } else {
            Err(serde::de::Error::custom(format!("`{text}` is no code")))
        }
    }
}

/// What a coded call takes: a code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Coded {
    /// The code.
    code: Code,
}

/// A reader written by hand that refuses a value is said to refuse it, and nothing of what it wrote is kept, since it may hold the value.
///
/// Scenario: a kind takes a code, whose own reader refuses a text that does not open with `c-` and writes the text in its message, and is handed the code `XYZW-secret-text`.
///
/// Expected behavior:
/// - the attempt fails with `config.violated` at `/code`, expecting a value that the type's own reader takes, and finding a string;
/// - no text of the failure holds the code.
#[test]
fn what_a_reader_written_by_hand_says_is_not_kept() {
    let kind = echo(Coded {
        code: Code("c-1".to_owned()),
    });

    let failure = settled(&kind, &json!({"code": "XYZW-secret-text"}))["failure"].clone();

    assert_eq!(
        failure["details"],
        json!({"at": "/code", "expected": "a value that the type's own reader takes", "found": "string"})
    );
    assert!(
        !texts(&failure)
            .iter()
            .any(|said| said.contains("XYZW-secret-text"))
    );
}
