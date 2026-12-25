// SPDX-License-Identifier: Apache-2.0
//! The library's one reader of a configuration: it reads what `serde_json` reads, a number with no fraction read as the whole number, and where it refuses one, its violation says where and what, and never the value.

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
use crate::places::{Indexed, Optional, indexed};
use crate::shop::{Refund, order, ready, texts};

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
    /// The item's mark, of one character.
    mark: char,
    /// The item's width and height.
    size: [u32; 2],
    /// The item's tag.
    tag: Tag,
}

/// A tag, which its own reader reads from a text that opens with `t-`, and refuses as serde's own readers do, with the text it found.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
struct Tag(String);

impl<'de> Deserialize<'de> for Tag {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        if text.starts_with("t-") {
            Ok(Self(text))
        } else {
            Err(serde::de::Error::invalid_value(
                serde::de::Unexpected::Str(&text),
                &"a tag",
            ))
        }
    }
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

/// Returns the parts of an item but the item inside it: labels, counts, marks, sizes and tags of any value, and shapes of every variant.
fn parts() -> impl Strategy<Value = (String, u32, Shape, char, [u32; 2], Tag)> {
    (
        "[a-z]{0,4}",
        any::<u32>(),
        shapes(),
        any::<char>(),
        any::<[u32; 2]>(),
        "t-[a-z]{0,3}".prop_map(Tag),
    )
}

/// Returns items, nested two deep, with labels, counts, marks, sizes and tags of any value.
fn items() -> impl Strategy<Value = Item> {
    let made = |(label, count, shape, mark, size, tag), inner: Option<Item>| Item {
        label,
        count,
        inner: inner.map(Box::new),
        shape,
        mark,
        size,
        tag,
    };
    let leaf = parts().prop_map(move |parts| made(parts, None));
    leaf.prop_recursive(2, 4, 1, move |inner| {
        (parts(), option::of(inner)).prop_map(move |(parts, inner)| made(parts, inner))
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

/// Returns each position of a shelf, as JSON writes it, at which a count, an item, a shape, a mark, a size or a tag stands, with what a violation there expects.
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
            "shape" => found.push((inside, "one of the variants `Flat`, `Round`, `Boxed`")),
            "mark" => found.push((inside, "a character")),
            "size" => found.push((inside, "an array of length 2")),
            "tag" => found.push((inside, "a value that the type's own reader takes")),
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

/// A violation's position is where the fault was planted, and no text of it holds the value that was planted.
///
/// Scenario: 256 generated shelves, whose names hold `/` and `~`, each with a long text planted at one of its positions that holds a count, an item, an enum's variant, a character, a list of fixed length or a tag whose reader written by hand refuses it in words of its own, at any depth, in a list or under a name.
///
/// Expected behavior:
/// - the attempt fails with `given.violated`, at the position planted, counted from `given`, expecting what that position takes, or at a tag a value that the type's own reader takes, since the words of a tag's reader are its own, and finding a string;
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

            prop_assert_eq!(&failure["type"], "given.violated");
            let at = format!("/config{at}");
            prop_assert_eq!(
                &failure["details"],
                &json!({"at": at, "expected": expected, "found": "string"})
            );
            prop_assert!(!texts(&failure).iter().any(|said| said.contains(&text)));
            Ok(())
        })
        .unwrap();
}

/// Returns configurations of the example kind: each field of any value, or one of its own type, its count at times a whole number written with a fraction, or left out, and at times a field more.
fn refunds() -> impl Strategy<Value = Value> {
    let field = |own: proptest::strategy::BoxedStrategy<Value>| {
        option::of(prop_oneof![values(), own.clone(), own])
    };
    (
        field("[a-z0-9]{0,4}".prop_map(Value::String).boxed()),
        field(
            prop_oneof![
                any::<u32>().prop_map(Value::from),
                any::<u32>().prop_map(|cents| Value::from(f64::from(cents)))
            ]
            .boxed(),
        ),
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

/// What holds a shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Shaped {
    /// The shape.
    shape: Shape,
}

/// Returns configurations of a shape: each variant as serde writes it, and enum values that serde does not write: an empty object, an object of two variants, a variant written with the value of another, a text that names no variant, and values that are not text.
fn shaped() -> impl Strategy<Value = Value> {
    let shape = prop_oneof![
        shapes().prop_map(|shape| serde_json::to_value(shape).unwrap()),
        Just(json!({})),
        Just(json!({"Flat": null, "Round": 1})),
        Just(json!({"Flat": null})),
        Just(json!({"Round": "one"})),
        Just(json!({"Boxed": 1})),
        "[A-Za-z]{0,6}".prop_map(Value::String),
        any::<i64>().prop_map(Value::from),
        Just(Value::Null),
        Just(json!(["Flat"])),
    ];
    shape.prop_map(|shape| json!({"shape": shape}))
}

/// Returns a value with each number of no fraction whose whole number of 64 bits is exact written as that whole number, as types §2.6 writes `1.0` as `1`.
fn canonical(value: &Value) -> Value {
    match value {
        Value::Number(number) if number.is_f64() => number
            .as_f64()
            .and_then(whole_of)
            .unwrap_or_else(|| value.clone()),
        Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
        Value::Object(members) => Value::Object(
            members
                .iter()
                .map(|(key, member)| (key.clone(), canonical(member)))
                .collect(),
        ),
        Value::Number(_) | Value::Null | Value::Bool(_) | Value::String(_) => value.clone(),
    }
}

/// Returns the whole number of 64 bits that a double of no fraction is, where it is one exactly, read from the double's whole decimal text.
fn whole_of(double: f64) -> Option<Value> {
    if double.fract() != 0.0 {
        return None;
    }
    let text = format!("{double:.0}");
    text.parse::<u64>()
        .map(Value::from)
        .or_else(|_| text.parse::<i64>().map(Value::from))
        .ok()
}

/// Returns what `serde_json` reads of a configuration as a `C`, its numbers of no fraction written as whole numbers, and written back as JSON.
fn read_as<C: DeserializeOwned + Serialize>(config: &Value) -> Result<Value, serde_json::Error> {
    serde_json::from_value::<C>(canonical(config)).map(|read| serde_json::to_value(read).unwrap())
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
    /// Counts by keys that are not texts.
    Indexed,
    /// Counts by a number that may be none.
    Optional,
    /// A shape, written as serde writes it or not.
    Shaped,
    /// Any object, read as JSON.
    Json,
}

/// What `serde_json` reads into a type, the library's reader reads the same, and what `serde_json` refuses, it refuses, with one difference, a number of no fraction, which the library reads as the whole number (types §2.6).
///
/// Scenario: 256 generated configurations of the example kind, each field of any JSON value, of its own type, or left out, with a field more at times; generated shelves; boxes whose size of two numbers is given none to three; counts by keys that are numbers, booleans, texts, labels, numbers that may be none and variants, and keys that none of those reads, among them texts that JSON's grammar of a number does not read whole; shapes as serde writes them and as it does not; and objects of any JSON value and of numbers written with a fraction, whole or not; each given to a kind that gives back what it is given, and each read by `serde_json` with its numbers of no fraction written as whole numbers. Before them, a list of the numbers past 2^53 written `1e19`, `9007199254740993.0`, `-9.0e18` and `1.8446744073709552e19`, which `serde_json` holds as doubles, the last of them 2^64, past every whole number of 64 bits.
///
/// Expected behavior:
/// - where `serde_json` reads the configuration so into the type, the attempt's result is what it read;
/// - where it refuses it, the attempt fails with `given.violated`;
/// - each number past 2^53 is read as the whole number of 64 bits that its double is, and 2^64 as a double.
#[test]
fn what_serde_json_reads_the_library_reads_the_same() {
    let refund = echo(order());
    let shelf = echo(Shelf {
        count: 0,
        items: Vec::new(),
        by: BTreeMap::new(),
    });
    let carton = echo(Carton { size: [1, 1] });
    let indexed_kind = echo(Indexed {
        numbered: BTreeMap::new(),
        flagged: BTreeMap::new(),
        labelled: BTreeMap::new(),
        sided: BTreeMap::new(),
    });
    let optional_kind = echo(Optional {
        optional: BTreeMap::new(),
    });
    let shaped_kind = echo(Shaped { shape: Shape::Flat });
    let json_kind = echo(Map::new());
    let texts = "[1e19, 9007199254740993.0, -9.0e18, 1.8446744073709552e19]";
    let past = json!({"numbers": serde_json::from_str::<Value>(texts).unwrap()});
    assert_eq!(settled(&json_kind, &past)["result"], canonical(&past));
    let fractions = prop_oneof![
        any::<i32>().prop_map(|whole| Value::from(f64::from(whole))),
        any::<i32>().prop_map(|whole| Value::from(f64::from(whole) + 0.5)),
    ];
    let members = prop_oneof![
        values(),
        fractions.clone(),
        vec(fractions, 0..3).prop_map(Value::Array)
    ];
    let objects = btree_map("[a-z]{1,3}", members, 0..4)
        .prop_map(|members| Value::Object(members.into_iter().collect()));
    let given = prop_oneof![
        refunds().prop_map(|config| (Takes::Refund, config)),
        shelves().prop_map(|shelf| (Takes::Shelf, serde_json::to_value(shelf).unwrap())),
        sizes().prop_map(|config| (Takes::Carton, config)),
        indexed().prop_flat_map(|(indexed, optional)| {
            prop_oneof![
                Just((Takes::Indexed, indexed)),
                Just((Takes::Optional, optional))
            ]
        }),
        shaped().prop_map(|config| (Takes::Shaped, config)),
        objects.prop_map(|config| (Takes::Json, config)),
    ];
    TestRunner::default()
        .run(&given, |(takes, config)| {
            let (body, read) = match takes {
                Takes::Refund => (settled(&refund, &config), read_as::<Refund>(&config)),
                Takes::Shelf => (settled(&shelf, &config), read_as::<Shelf>(&config)),
                Takes::Carton => (settled(&carton, &config), read_as::<Carton>(&config)),
                Takes::Indexed => (settled(&indexed_kind, &config), read_as::<Indexed>(&config)),
                Takes::Optional => (
                    settled(&optional_kind, &config),
                    read_as::<Optional>(&config),
                ),
                Takes::Shaped => (settled(&shaped_kind, &config), read_as::<Shaped>(&config)),
                Takes::Json => (settled(&json_kind, &config), Ok(canonical(&config))),
            };

            if let Ok(read) = read {
                prop_assert_eq!(&body["result"], &read);
            } else {
                prop_assert_eq!(&body["failure"]["type"], "given.violated");
            }
            Ok(())
        })
        .unwrap();
}

/// A code, which its own reader reads from a text that opens with `c-` and goes on, refusing one that does not open so with the text in its message, and one that stops at `c-` as serde's own readers refuse, in words of its own.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
struct Code(String);

impl<'de> Deserialize<'de> for Code {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        if !text.starts_with("c-") {
            Err(serde::de::Error::custom(format!("`{text}` is no code")))
        } else if text == "c-" {
            let expected = &"a code that goes on after its opening `c-`";
            Err(serde::de::Error::invalid_value(
                serde::de::Unexpected::Str(&text),
                expected,
            ))
        } else {
            Ok(Self(text))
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

/// A reader written by hand that refuses a value is said to refuse it, and nothing of what it wrote is kept, since it may hold the value (errors §1).
///
/// Scenario: a kind takes a code, whose own reader refuses a text that does not open with `c-` and writes the text in its message, and refuses the text `c-` as serde's own readers refuse, in words of its own; it is handed the code `XYZW-secret-text`, then `c-`.
///
/// Expected behavior:
/// - the attempt fails with `given.violated` at `/config/code`, expecting a value that the type's own reader takes, and finding a string;
/// - no text of the failure holds the code, or the words of the code's reader.
#[test]
fn what_a_reader_written_by_hand_says_is_not_kept() {
    let kind = echo(Coded {
        code: Code("c-1".to_owned()),
    });
    for given in ["XYZW-secret-text", "c-"] {
        let failure = settled(&kind, &json!({"code": given}))["failure"].clone();

        let expected = "a value that the type's own reader takes";
        let details = json!({"at": "/config/code", "expected": expected, "found": "string"});
        assert_eq!(failure["details"], details, "{given}");
        let said = texts(&failure);
        assert!(
            !said
                .iter()
                .any(|text| text.contains("XYZW") || text.contains("goes on"))
        );
    }
}
