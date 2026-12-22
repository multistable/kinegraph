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
/// Scenario: the example's handler is made a kind under texts with no namespace, no version, an empty version, a version of another form, a namespace of another form, an empty namespace and an empty name; with a timeout of 0 seconds; with failures whose error type is of no form, of another namespace, stated twice and undescribed; and with an empty description.
///
/// Expected behavior:
/// - each is refused, and the refusal says the reason as the table gives it.
#[test]
fn a_kind_or_a_failure_that_no_manifest_states_is_refused() {
    const SHOUTED: StatedFailure = StatedFailure::new("shop.Busy", "Busy.");
    const ELSEWHERE: StatedFailure = StatedFailure::new("bank.busy", "Busy.");
    const UNSAID: StatedFailure = StatedFailure::new("shop.quiet", " ");
    let cases: [(&str, With, String); 13] = [
        ("refund@1", |kind| kind, format!("refund@1: {KIND}")),
        ("shop.refund", |kind| kind, format!("shop.refund: {KIND}")),
        ("shop.refund@", |kind| kind, format!("shop.refund@: {KIND}")),
        ("shop.refund@1.0+b", |kind| kind, format!("shop.refund@1.0+b: {KIND}")),
        ("Shop.refund@1", |kind| kind, format!("Shop.refund@1: {KIND}")),
        (".refund@1", |kind| kind, format!(".refund@1: {KIND}")),
        ("shop.@1", |kind| kind, format!("shop.@1: {KIND}")),
        ("shop.refund@1", |kind| kind.timeout_seconds(0), "shop.refund@1: `timeout_seconds` is a whole number of seconds, 1 at least".to_owned()),
        ("shop.refund@1", |kind| kind.failure(&SHOUTED), "shop.Busy: an error type is two parts or more joined by dots, each a lower-case letter and then lower-case letters, digits and `_` (errors §2)".to_owned()),
        ("shop.refund@1", |kind| kind.failure(&ELSEWHERE), "bank.busy: a kind's error type opens with its namespace, `shop.`, and this one does not".to_owned()),
        ("shop.refund@1", |kind| kind.failure(&BUSY).failure(&BUSY), "shop.refund@1: `shop.busy` is stated twice, and a kind states it once".to_owned()),
        ("shop.refund@1", |kind| kind.failure(&UNSAID), "shop.quiet: a failure is described, and this one is not".to_owned()),
        ("Shop.refund@1", |kind| kind.failure(&SHOUTED), format!("Shop.refund@1: {KIND}")),
    ];

    for (kind, with, why) in cases {
        assert_eq!(refusal(kind, with), why, "{kind}");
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
/// - each is refused, and the refusal says the reason, naming the type and the field where it is theirs.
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
            "Bare: every field has a description, a doc comment, and `stamp` has none".to_owned(),
            "Open: a configuration is an exact object, so its type is a struct that says `#[serde(deny_unknown_fields)]`".to_owned(),
            "Plain: a configuration is an exact object, so its type is a struct that says `#[serde(deny_unknown_fields)]`".to_owned(),
            "Misnamed: `x-takes` is `\"literal\"`, and a position is marked by `kinegraph_sdk::takes`: `expression`, `template` or `secret`".to_owned(),
            "an example's configuration, as the manifest writes it, is not read by `Stamped`: it expected one of the fields `order_id` at `/stamped`, and found string. A type may write what it does not read, such as a field that serde skips as it reads".to_owned(),
            "an example's configuration holds an object with the key `$expr`, which a document reads as an expression, and an example's configuration holds literals alone (manifest §4)".to_owned(),
            "an example's output cannot be written as JSON: key must be a string".to_owned(),
            "shop.order@1: a kind of a handler's library holds one example at least (manifest §4)".to_owned(),
        ]
    );
}
