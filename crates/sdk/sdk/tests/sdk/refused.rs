// SPDX-License-Identifier: Apache-2.0
//! What no manifest can state, refused where the manifest is worked out, with its reason.

use std::collections::BTreeMap;

use kinegraph_sdk::{Effect, Failed, Job, NotAnEffect, StatedFailure, effect};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::shop::{BUSY, Receipt, Refund, order, refunds};

/// Why a kind is refused whose text is not written as a node writes one.
const KIND: &str = "a kind is written as a node writes it, its namespace, its name and its version, as in `shop.refund@1` (document §2)";

/// What a case adds to the kind that the example's handler is made.
type With = fn(Effect<Refund, Receipt>) -> Effect<Refund, Receipt>;

/// Returns the reason why the manifest of a kind made by the example's handler, with what `with` adds, is refused.
fn refusal(kind: &str, with: With) -> String {
    let made = with(effect(kind, "Refund an order.", refunds).example(
        order(),
        Receipt {
            refund_id: "r1".to_owned(),
        },
    ));
    made.manifest().unwrap_err().to_string()
}

/// A kind's text that a node does not write, a timeout of no second, and a failure that the kind cannot state are each refused with the reason.
///
/// Scenario: the example's handler is made a kind under texts with no namespace, no version, an empty version, a version of another form, a namespace of another form, an empty namespace, an empty name, a name one past 128 characters and a version one past 64; with a timeout of 0 seconds; with failures whose error type is of no form, of another namespace, of a namespace that the kind's opens, stated twice and undescribed; and with an empty description.
///
/// Expected behavior:
/// - each is refused, and the refusal opens with the kind and says the reason as the table gives it;
/// - a name of 128 characters and a version of 64 are not refused.
#[test]
fn a_kind_or_a_failure_that_no_manifest_states_is_refused() {
    const SHOUTED: StatedFailure = StatedFailure::new("shop.Busy", "Busy.");
    const ELSEWHERE: StatedFailure = StatedFailure::new("bank.busy", "Busy.");
    const UNSAID: StatedFailure = StatedFailure::new("shop.quiet", " ");
    const LONGER: StatedFailure = StatedFailure::new("shopping.busy", "Busy.");
    let named = format!("shop.{}@1", "n".repeat(129));
    let versioned = format!("shop.refund@{}", "1".repeat(65));
    let cases: [(&str, With, String); 16] = [
        ("refund@1", |kind| kind, format!("refund@1: {KIND}")),
        ("shop.refund", |kind| kind, format!("shop.refund: {KIND}")),
        ("shop.refund@", |kind| kind, format!("shop.refund@: {KIND}")),
        ("shop.refund@1.0+b", |kind| kind, format!("shop.refund@1.0+b: {KIND}")),
        ("Shop.refund@1", |kind| kind, format!("Shop.refund@1: {KIND}")),
        (".refund@1", |kind| kind, format!(".refund@1: {KIND}")),
        ("shop.@1", |kind| kind, format!("shop.@1: {KIND}")),
        (&named, |kind| kind, format!("{named}: {KIND}")),
        (&versioned, |kind| kind, format!("{versioned}: {KIND}")),
        ("shop.refund@1", |kind| kind.timeout_seconds(0), "shop.refund@1: `timeout_seconds` is a whole number of seconds, from 1 to 4,294,967,295".to_owned()),
        ("shop.refund@1", |kind| kind.failure(&SHOUTED), "shop.refund@1: shop.Busy: an error type is two parts or more joined by dots, each a lower-case letter and then lower-case letters, digits and `_` (errors §2)".to_owned()),
        ("shop.refund@1", |kind| kind.failure(&ELSEWHERE), "shop.refund@1: bank.busy: a kind's error type opens with its namespace, `shop.`, and this one does not".to_owned()),
        ("shop.refund@1", |kind| kind.failure(&BUSY).failure(&BUSY), "shop.refund@1: `shop.busy` is stated twice, and a kind states it once".to_owned()),
        ("shop.refund@1", |kind| kind.failure(&LONGER), "shop.refund@1: shopping.busy: a kind's error type opens with its namespace, `shop.`, and this one does not".to_owned()),
        ("shop.refund@1", |kind| kind.failure(&UNSAID), "shop.refund@1: shop.quiet: a failure is described, and this one is not".to_owned()),
        ("Shop.refund@1", |kind| kind.failure(&SHOUTED), format!("Shop.refund@1: {KIND}")),
    ];

    for (kind, with, why) in cases {
        assert_eq!(refusal(kind, with), why, "{kind}");
    }
    for longest in [
        format!("shop.{}@1", "n".repeat(128)),
        format!("shop.refund@{}", "1".repeat(64)),
    ] {
        let kind = effect(&longest, "Refund an order.", refunds).example(
            order(),
            Receipt {
                refund_id: "r1".to_owned(),
            },
        );
        assert!(kind.manifest().is_ok(), "{longest}");
    }
    let undescribed = effect("shop.refund@1", "  ", refunds).example(
        order(),
        Receipt {
            refund_id: "r1".to_owned(),
        },
    );
    assert_eq!(
        undescribed.manifest().unwrap_err().to_string(),
        "shop.refund@1: a kind says what its node does, in its description"
    );
}

/// What a plain order gives, with a field that says nothing of itself.
#[derive(Clone, Serialize, JsonSchema)]
struct Bare {
    /// The slip's id.
    slip_id: String,
    stamp: String,
}

/// What an order takes, which takes other fields too.
#[derive(Serialize, Deserialize, JsonSchema)]
struct Open {
    /// The order.
    order_id: String,
}

/// What an order takes, as a text alone.
#[derive(Serialize, Deserialize, JsonSchema)]
struct Plain(String);

/// What an order takes, with a field that it writes and does not read.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Stamped {
    /// The order.
    order_id: String,
    /// When it was stamped, which it writes and does not read.
    #[serde(skip_deserializing)]
    stamped: String,
}

/// What an order takes, with labels by their names.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Labelled {
    /// The labels, by their names.
    labels: BTreeMap<String, String>,
}

/// What an order takes, with a position that says it takes a form of value that none is.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Misnamed {
    /// The order.
    #[schemars(extend("x-takes" = "literal"))]
    order_id: String,
}

/// What an order gives, with counts by their bytes, which JSON writes no key of.
#[derive(Clone, Serialize, JsonSchema)]
struct Counted {
    /// The counts.
    counts: BTreeMap<Vec<u8>, u32>,
}

/// Returns the reason why a kind of the configuration and the output given is refused.
fn refused<C, O>(config: C, output: O) -> String
where
    C: Serialize + serde::de::DeserializeOwned + JsonSchema + Send + Sync + 'static,
    O: Serialize + JsonSchema + Send + Sync + 'static + Clone,
{
    let given = output.clone();
    let handler = move |_job: Job, _config: C| {
        let given = given.clone();
        async move { Ok::<O, Failed>(given) }
    };
    let refusal: NotAnEffect = effect("shop.order@1", "Order an order.", handler)
        .example(config, output)
        .manifest()
        .unwrap_err();
    refusal.to_string()
}

/// A configuration or an output of which no manifest can state the schema, and an example that no manifest can hold, are each refused with the reason.
///
/// Scenario: kinds are made whose output has a field with no doc comment; whose configuration takes other fields, or is a text; whose position is marked with a value that no mark writes; whose example's configuration is not read back as it is written, holds an object with the key `$expr`, or whose output JSON cannot write; and one with no example.
///
/// Expected behavior:
/// - each is refused, and the refusal opens with the kind and says the reason, naming the type and the field where it is theirs.
#[test]
fn a_type_or_an_example_that_no_manifest_states_is_refused() {
    let slip = Receipt {
        refund_id: "r".to_owned(),
    };
    let expression = Labelled {
        labels: BTreeMap::from([("$expr".to_owned(), "1".to_owned())]),
    };
    let counted = Counted {
        counts: BTreeMap::from([(vec![1], 1)]),
    };
    let none = effect("shop.order@1", "Order an order.", refunds)
        .manifest()
        .unwrap_err();

    assert_eq!(
        [
            refused(order(), Bare { slip_id: "s".to_owned(), stamp: "t".to_owned() }),
            refused(Open { order_id: "o".to_owned() }, slip.clone()),
            refused(Plain("o".to_owned()), slip.clone()),
            refused(Misnamed { order_id: "o".to_owned() }, slip.clone()),
            refused(Stamped { order_id: "o".to_owned(), stamped: "now".to_owned() }, slip.clone()),
            refused(expression, slip.clone()),
            refused(order(), counted),
            none.to_string(),
        ],
        [
            "shop.order@1: Bare: every field has a description, a doc comment, and `stamp` has none".to_owned(),
            "shop.order@1: Open: a configuration is an exact object, so its type is a struct that says `#[serde(deny_unknown_fields)]`".to_owned(),
            "shop.order@1: Plain: a configuration is an exact object, so its type is a struct that says `#[serde(deny_unknown_fields)]`".to_owned(),
            "shop.order@1: Misnamed: `x-takes` is `\"literal\"`, and a position is marked by `kinegraph_sdk::takes`: `expression`, `template` or `secret`".to_owned(),
            "shop.order@1: an example's configuration, as the manifest writes it, is not read by `Stamped`: it expected one of the fields `order_id` at `/stamped`, and found string. A type may write what it does not read, such as a field that serde skips as it reads".to_owned(),
            "shop.order@1: an example's configuration holds an object with the key `$expr`, which a document reads as an expression, and an example's configuration holds literals alone (manifest §4)".to_owned(),
            "shop.order@1: an example's output cannot be written as JSON: key must be a string".to_owned(),
            "shop.order@1: a kind of a handler's library holds one example at least (manifest §4)".to_owned(),
        ]
    );
}

/// Where a parcel goes, with a field that says nothing of itself.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Address {
    /// The city.
    city: String,
    street: String,
}

/// What a parcel takes: where it goes.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Parcel {
    /// Where it goes.
    to: Address,
}

/// How a parcel is wrapped, of a variant with a field that says nothing of itself.
#[derive(Serialize, Deserialize, JsonSchema)]
enum Wrapping {
    /// In paper.
    Paper,
    /// In a box.
    Boxed {
        /// The box's width.
        width: u32,
        height: u32,
    },
}

/// A note, of one field that says nothing of itself.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Note {
    text: String,
}

/// What a noted order takes: a note.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Noted {
    /// The note.
    note: Note,
}

/// What a wrapped parcel takes: how it is wrapped.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Wrapped {
    /// How it is wrapped.
    wrapping: Wrapping,
}

/// When the payment desk opens again, with a field that says nothing of itself.
#[derive(Serialize, JsonSchema)]
struct Window {
    /// The hour at which it opens.
    opens_at: String,
    closes_at: String,
}

/// Every field has a description at any depth: of a type that a field names, of a variant of an enum, and of a failure's details.
///
/// Scenario: kinds are made whose configuration names a type with a field that has no doc comment; whose configuration names a type of that one field alone; whose configuration names an enum with a variant of such a field; and that states a failure whose details are of a type with one.
///
/// Expected behavior:
/// - each is refused, and the refusal names the type that the schema is of and the field: a type of one field is no variant of an enum.
#[test]
fn a_field_with_no_description_is_refused_at_any_depth() {
    const CLOSED: StatedFailure<Window> = StatedFailure::new("shop.closed", "Closed.");
    let slip = Receipt {
        refund_id: "r".to_owned(),
    };
    let parcel = Parcel {
        to: Address {
            city: "c".to_owned(),
            street: "s".to_owned(),
        },
    };
    let wrapped = Wrapped {
        wrapping: Wrapping::Boxed {
            width: 1,
            height: 1,
        },
    };

    let noted = Noted {
        note: Note {
            text: "t".to_owned(),
        },
    };

    let refusals = [
        refused(parcel, slip.clone()),
        refused(noted, slip.clone()),
        refused(wrapped, slip),
        refusal("shop.refund@1", |kind| kind.failure(&CLOSED)),
    ];

    assert_eq!(
        refusals,
        [
            "shop.order@1: Parcel: every field has a description, a doc comment, and `street` has none",
            "shop.order@1: Noted: every field has a description, a doc comment, and `text` has none",
            "shop.order@1: Wrapped: every field has a description, a doc comment, and `height` has none",
            "shop.refund@1: Window: every field has a description, a doc comment, and `closes_at` has none",
        ]
    );
}

/// What an order takes, which its schema says is an object and which serde writes and reads as a text.
#[derive(JsonSchema)]
#[schemars(deny_unknown_fields)]
struct Texted {
    /// The order.
    order_id: String,
}

impl Serialize for Texted {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.order_id)
    }
}

impl<'de> Deserialize<'de> for Texted {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(|order_id| Self { order_id })
    }
}

/// A configuration that serde writes as no object, where its schema says it is one, is refused.
///
/// Scenario: a kind takes a type whose schema is an exact object, which serde writes and reads as a text, by code written by hand.
///
/// Expected behavior:
/// - it is refused as an example's configuration written as a text.
#[test]
fn a_configuration_that_serde_writes_as_no_object_is_refused() {
    let slip = Receipt {
        refund_id: "r".to_owned(),
    };

    let refusal = refused(
        Texted {
            order_id: "o1".to_owned(),
        },
        slip,
    );

    assert_eq!(
        refusal,
        "shop.order@1: an example's configuration is written as `\"o1\"`, and a configuration is an object"
    );
}
