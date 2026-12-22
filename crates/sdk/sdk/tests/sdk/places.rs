// SPDX-License-Identifier: Apache-2.0
//! Where a violation stands, and what it says there, where serde reads a value out of what it first took whole, and where an enum's value is a text; and a configuration whose maps are keyed by what is not a text.

use std::collections::BTreeMap;

use kinegraph_sdk::{Failed, Job, effect};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::handed::handed;
use crate::shop::{manifest_of, ready, texts};

/// What a box takes, flattened into the parcel that holds it.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
struct Size {
    /// The width.
    width: u32,
}

/// How a parcel is packed: internally tagged.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind")]
enum Packing {
    /// In a box, of a width.
    Boxed {
        /// The width.
        width: u32,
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
        packing: Packing::Boxed { width: 1 },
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
/// Scenario: a parcel, whose size is flattened into it, whose packing is internally tagged and whose outline is externally tagged, is given a long text as its size's width; then as its packing's width; then the outline `Boxed`, a variant of fields, written as a text.
///
/// Expected behavior:
/// - the width of the flattened size stands at the parcel's place, the whole configuration, which is an object, and was expected as `u32` at a place inside it;
/// - the width of the packing stands at the packing's place, an object, and was expected as `u32` at a place inside it;
/// - the outline stands at its own place, a text, where a struct variant was expected, and not at a place of the variant's, which the configuration does not have;
/// - no text of a failure holds the text that was given.
#[test]
fn a_violation_says_what_is_true_of_the_place_that_the_reader_reached() {
    let long = "WIDE-AS-THE-SEA";
    let config = |width: Value, packed: Value, outline: Value| json!({"label": "p", "width": width, "packing": {"kind": "Boxed", "width": packed}, "outline": outline});

    let flattened = violated(&config(json!(long), json!(1), json!("Flat")));
    let tagged = violated(&config(json!(1), json!(long), json!("Flat")));
    let written = violated(&config(json!(1), json!(1), json!("Boxed")));

    assert_eq!(
        [&flattened.0, &tagged.0, &written.0],
        [
            &json!({"at": "", "expected": "u32, at a place inside this one", "found": "object"}),
            &json!({"at": "/packing", "expected": "u32, at a place inside this one", "found": "object"}),
            &json!({"at": "/outline", "expected": "struct variant", "found": "string"}),
        ]
    );
    for (_, failure) in [flattened, tagged, written] {
        assert!(!texts(&failure).iter().any(|said| said.contains(long)));
    }
}

/// A label, read as the text that it holds.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Label(pub(crate) String);

/// Counts by keys that are not texts: a number, a boolean and a newtype over a text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Indexed {
    /// Counts by a number.
    pub(crate) numbered: BTreeMap<u32, u32>,
    /// Counts by a boolean.
    pub(crate) flagged: BTreeMap<bool, u32>,
    /// Counts by a label.
    pub(crate) labelled: BTreeMap<Label, u32>,
}

/// A kind whose configuration holds maps keyed by a number, a boolean and a newtype is made with an example, and its attempt reads such maps.
///
/// Scenario: a kind that gives back counts by a number, a boolean and a label, states an example with an entry in each map, and is handed counts of other entries.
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
    };
    let handler = |_job: Job, given: Indexed| async move { Ok::<Indexed, Failed>(given) };
    let kind = effect("shop.tally@1", "Give back counts.", handler).example(counts.clone(), counts);
    let handed_counts =
        json!({"numbered": {"12": 4}, "flagged": {"false": 5}, "labelled": {"b": 6}});

    let manifest = manifest_of(&kind);
    let body = ready(kind.attempt(&handed("shop.tally@1", &handed_counts, &[]), None)).unwrap();

    assert_eq!(
        manifest["examples"][0]["with"],
        json!({"numbered": {"7": 1}, "flagged": {"true": 2}, "labelled": {"a": 3}})
    );
    assert_eq!(serde_json::to_value(body).unwrap()["result"], handed_counts);
}
