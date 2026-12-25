// SPDX-License-Identifier: Apache-2.0
//! Where a violation stands, and what it says there, where serde reads a value out of what it first took whole, and where an enum's value is a text; and a configuration whose maps are keyed by what is not a text, with the configurations of such maps that the reader's property is given.

use std::collections::BTreeMap;

use kinegraph_sdk::{Failed, Job, effect};
use proptest::collection::btree_map;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use schemars::JsonSchema;
use serde::ser::SerializeMap as _;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Value, json};

use crate::handed::handed;
use crate::shop::{manifest_of, ready, texts};

/// What a box takes, flattened into the parcel that holds it.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
struct Size {
    /// The width.
    width: u32,
}

/// A box's lid.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
struct Lid {
    /// Whether it is shut.
    shut: bool,
}

/// How a parcel is packed: internally tagged.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind")]
enum Packing {
    /// In a box, of a width, under a lid.
    Boxed {
        /// The width.
        width: u32,
        /// The lid.
        lid: Lid,
    },
}

/// The shape of a parcel: externally tagged, of a variant of fields.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
enum Outline {
    /// Flat.
    Flat,
    /// Boxed, of a width.
    Boxed {
        /// The width.
        width: u32,
    },
}

/// A parcel: a label, a size flattened into it, a packing and an outline.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
struct Parcel {
    /// The label.
    label: String,
    /// The size, whose fields stand among the parcel's.
    #[serde(flatten)]
    size: Size,
    /// How it is packed.
    packing: Packing,
    /// Its outline.
    outline: Outline,
}

/// Returns the violation and the message of an attempt of a kind that takes a parcel, given the configuration.
fn violated(config: &Value) -> (Value, Value) {
    let parcel = Parcel {
        label: "p".to_owned(),
        size: Size { width: 1 },
        packing: Packing::Boxed {
            width: 1,
            lid: Lid { shut: true },
        },
        outline: Outline::Flat,
    };
    let handler = |_job: Job, given: Parcel| async move { Ok::<Parcel, Failed>(given) };
    let kind = effect("shop.parcel@1", "Send a parcel.", handler).example(parcel.clone(), parcel);
    let body = ready(kind.attempt(&handed("shop.parcel@1", config, &[]), None)).unwrap();
    let failure = serde_json::to_value(body).unwrap()["failure"].clone();
    (failure["details"].clone(), failure)
}

/// A violation names a place that the configuration has and says what is true of it, where serde reads a value out of what it first took whole, and where an enum's value is a text.
///
/// Scenario: a parcel, whose size is flattened into it, whose packing is internally tagged and whose outline is externally tagged, is given a long text as its size's width; then as its packing's width; then the outline `Boxed`, a variant of fields, written as a text; then a packing whose lid lacks its one field.
///
/// Expected behavior:
/// - each place is counted from `given`, under `config`;
/// - the width of the flattened size stands at the parcel's place, the whole configuration, `/config`, which is an object, and was expected as `u32` at a place inside it;
/// - the width of the packing stands at the packing's place, an object, and was expected as `u32` at a place inside it;
/// - the outline stands at its own place, a text, where a struct variant was expected, and not at a place of the variant's, which the configuration does not have;
/// - the field that the lid lacks is named as a field of the packing, `/config/packing/shut`, not `/config/packing/lid/shut`: the limit that the head of `read.rs` states, since the packing is read out of what serde first took whole;
/// - no text of a failure holds the text that was given.
#[test]
fn a_violation_says_what_is_true_of_the_place_that_the_reader_reached() {
    let long = "WIDE-AS-THE-SEA";
    let config = |width: Value, packed: Value, outline: Value| json!({"label": "p", "width": width, "packing": {"kind": "Boxed", "width": packed, "lid": {"shut": true}}, "outline": outline});

    let flattened = violated(&config(json!(long), json!(1), json!("Flat")));
    let tagged = violated(&config(json!(1), json!(long), json!("Flat")));
    let written = violated(&config(json!(1), json!(1), json!("Boxed")));
    let mut lidless = config(json!(1), json!(1), json!("Flat"));
    lidless["packing"]["lid"] = json!({});
    let limit = violated(&lidless);

    assert_eq!(
        [&flattened.0, &tagged.0, &written.0],
        [
            &json!({"at": "/config", "expected": "u32, at a place inside this one", "found": "object"}),
            &json!({"at": "/config/packing", "expected": "u32, at a place inside this one", "found": "object"}),
            &json!({"at": "/config/outline", "expected": "struct variant", "found": "string"}),
        ]
    );
    // The limit: the lid's field is named at the place that the reader reached.
    assert_eq!(
        limit.0,
        json!({"at": "/config/packing/shut", "expected": "a value, which the field requires", "found": "missing"})
    );
    for (_, failure) in [flattened, tagged, written] {
        assert!(!texts(&failure).iter().any(|said| said.contains(long)));
    }
}

/// A label, read as the text that it holds.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Label(pub(crate) String);

/// A side, read as a key from its variant's name.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub(crate) enum Side {
    /// The left.
    Left,
    /// The right.
    Right,
}

/// Counts by keys that are not texts: a number, a boolean, a newtype over a text and a variant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Indexed {
    /// Counts by a number.
    pub(crate) numbered: BTreeMap<u32, u32>,
    /// Counts by a boolean.
    pub(crate) flagged: BTreeMap<bool, u32>,
    /// Counts by a label.
    pub(crate) labelled: BTreeMap<Label, u32>,
    /// Counts by a side.
    pub(crate) sided: BTreeMap<Side, u32>,
}

/// Counts by a number that may be none, which `serde_json` reads as a key and does not write as one.
#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Optional {
    /// Counts by a number that may be none.
    pub(crate) optional: BTreeMap<Option<u32>, u32>,
}

impl Serialize for Optional {
    /// Writes each key as its number's text, and none as `none`, which no key that is read gives.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let written: BTreeMap<String, u32> = self
            .optional
            .iter()
            .map(|(key, count)| {
                (
                    key.map_or_else(|| "none".to_owned(), |key| key.to_string()),
                    *count,
                )
            })
            .collect();
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("optional", &written)?;
        map.end()
    }
}

/// Returns configurations of counts by keys, of an [`Indexed`] and of an [`Optional`]: each map's keys numbers, booleans, texts, variants' names, and texts that JSON's grammar of a number does not read whole, as JSON writes keys.
pub(crate) fn indexed() -> impl Strategy<Value = (Value, Value)> {
    let odd = [
        "-1", "1.5", "+1", "01", "1.", ".5", "inf", "NaN", "-0", " 1", "1 ", "Left", "Right",
        "left",
    ];
    let key = prop_oneof![
        any::<u32>().prop_map(|number| number.to_string()),
        Just("true".to_owned()),
        Just("false".to_owned()),
        "[a-z]{0,3}",
        proptest::sample::select(odd.to_vec()).prop_map(str::to_owned),
    ];
    let counts = btree_map(key, any::<u32>(), 0..3);
    let maps = (
        counts.clone(),
        counts.clone(),
        counts.clone(),
        counts.clone(),
        counts,
    );
    maps.prop_map(|(numbered, flagged, labelled, sided, optional)| {
        let indexed =
            json!({"numbered": numbered, "flagged": flagged, "labelled": labelled, "sided": sided});
        (indexed, json!({"optional": optional}))
    })
}

/// A kind whose configuration holds maps keyed by a number, a boolean, a newtype and a variant is made with an example, and its attempt reads such maps.
///
/// Scenario: a kind that gives back counts by a number, a boolean, a label and a side, states an example with an entry in each map, and is handed counts of other entries.
///
/// Expected behavior:
/// - its manifest is given, with the example as serde writes it, its keys as texts;
/// - the attempt's result is the counts handed, as serde writes it.
#[test]
fn a_map_keyed_by_a_number_a_boolean_or_a_newtype_is_read() {
    let counts = Indexed {
        numbered: BTreeMap::from([(7, 1)]),
        flagged: BTreeMap::from([(true, 2)]),
        labelled: BTreeMap::from([(Label("a".to_owned()), 3)]),
        sided: BTreeMap::from([(Side::Left, 5)]),
    };
    let handler = |_job: Job, given: Indexed| async move { Ok::<Indexed, Failed>(given) };
    let kind = effect("shop.tally@1", "Give back counts.", handler).example(counts.clone(), counts);
    let handed_counts = json!({"numbered": {"12": 4}, "flagged": {"false": 5}, "labelled": {"b": 6}, "sided": {"Right": 8}});

    let manifest = manifest_of(&kind);
    let body = ready(kind.attempt(&handed("shop.tally@1", &handed_counts, &[]), None)).unwrap();

    assert_eq!(
        manifest["examples"][0]["with"],
        json!({"numbered": {"7": 1}, "flagged": {"true": 2}, "labelled": {"a": 3}, "sided": {"Left": 5}})
    );
    assert_eq!(serde_json::to_value(body).unwrap()["result"], handed_counts);
}

/// A key read as a number is read as `serde_json` reads one: by JSON's grammar of a number, with nothing around it.
///
/// Scenario: counts by a number are given under one key at a time, of `1`, `-1`, `-0`, `1e2`, `1.0`, `+1`, `01`, `1.`, `.5`, `inf`, `NaN`, ` 1` and `1 `, to a kind that gives back what it is given.
///
/// Expected behavior:
/// - `1` is read as the number 1, and every other key is refused with `given.violated`;
/// - `serde_json` reads each so too.
#[test]
fn a_key_read_as_a_number_is_held_to_the_grammar_of_a_number() {
    let none = Indexed {
        numbered: BTreeMap::new(),
        flagged: BTreeMap::new(),
        labelled: BTreeMap::new(),
        sided: BTreeMap::new(),
    };
    let handler = |_job: Job, given: Indexed| async move { Ok::<Indexed, Failed>(given) };
    let kind = effect("shop.tally@1", "Give back counts.", handler).example(none.clone(), none);
    let keys = [
        "1", "-1", "-0", "1e2", "1.0", "+1", "01", "1.", ".5", "inf", "NaN", " 1", "1 ",
    ];

    let read: Vec<(&str, bool, bool)> = keys
        .into_iter()
        .map(|key| {
            let config = json!({"numbered": {key: 2}, "flagged": {}, "labelled": {}, "sided": {}});
            let body = ready(kind.attempt(&handed("shop.tally@1", &config, &[]), None)).unwrap();
            let gave = serde_json::to_value(body).unwrap().get("result").is_some();
            (key, gave, serde_json::from_value::<Indexed>(config).is_ok())
        })
        .collect();

    let expected: Vec<(&str, bool, bool)> = keys
        .into_iter()
        .map(|key| (key, key == "1", key == "1"))
        .collect();
    assert_eq!(read, expected);
}
