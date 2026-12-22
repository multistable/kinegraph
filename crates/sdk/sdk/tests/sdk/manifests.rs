// SPDX-License-Identifier: Apache-2.0
//! The manifest that `effect` works out of a handler's types and of what is stated beside them, held to the schema of a manifest and to the check.

use std::time::Duration;

use check::{check_lock_file, check_manifest, parse};
use kinegraph_sdk::{ConnectionField, Failed, Job, Retryable, StatedFailure, effect};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::shop::{Receipt, Refund, manifest_of, order, refund};

/// The schema that every manifest passes.
const SCHEMA: &str = include_str!("../../../../../contracts/schemas/manifest.v1.json");

/// The schema that every lock file passes.
const LOCK_SCHEMA: &str = include_str!("../../../../../contracts/schemas/lock.v1.json");

/// Returns what keeps a text from passing a schema, each as the validator says it.
fn unmet(schema: &str, text: &str) -> Vec<String> {
    let schema: Value = serde_json::from_str(schema).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    (validator.iter_errors(&serde_json::from_str(text).unwrap()))
        .map(|error| error.to_string())
        .collect()
}

/// Refuses a manifest, as text, that does not pass the schema of a manifest or that the check refuses.
pub(crate) fn passes(manifest: &str) {
    assert_eq!(unmet(SCHEMA, manifest), Vec::<String>::new());
    check_manifest(&parse(manifest, None).unwrap()).unwrap();
}

/// Refuses a lock file, as text, that does not pass the schema of a lock file or that the check refuses.
pub(crate) fn locks(lock_file: &str) {
    assert_eq!(unmet(LOCK_SCHEMA, lock_file), Vec::<String>::new());
    check_lock_file(&parse(lock_file, None).unwrap()).unwrap();
}

/// The manifest of manifest §1's example is worked out of its handler, passes its schema and the check.
///
/// Scenario: the kind `shop.refund@1` is written as a handler, with its configuration, its output, a failure, its retry and an example, and its manifest is read back.
///
/// Expected behavior:
/// - the manifest is the page's example, with a description on each field and each type, and the format of `cents` that its type gives;
/// - it passes `contracts/schemas/manifest.v1.json`;
/// - the check takes it.
#[test]
fn the_example_kind_states_what_its_code_says() {
    let kind = refund();

    let stated = manifest_of(&kind);

    assert_eq!(
        stated,
        json!({
            "shape": "effect",
            "manifest": 1,
            "kind": "shop.refund",
            "version": "1",
            "description": "Refund an order at the shop's payment desk.",
            "config": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "order_id": {"type": "string", "description": "The order to refund.", "x-takes": "expression"},
                    "cents": {"type": "integer", "format": "uint32", "minimum": 1, "description": "How much to refund, in cents.", "x-takes": "expression"},
                    "note": {"type": "string", "description": "A note for the customer, which is empty where a node writes none.", "default": "", "x-takes": "template"}
                },
                "required": ["order_id", "cents"],
                "description": "What a refund takes."
            },
            "ports": {"main": {"schema": {
                "type": "object",
                "properties": {"refund_id": {"type": "string", "description": "The refund's id at the payment desk."}},
                "required": ["refund_id"],
                "description": "What a refund gives."
            }}},
            "failures": {"shop.busy": {"description": "The payment desk is closed, and opens again."}},
            "retry": {"attempts": 3},
            "examples": [{"with": {"order_id": "o1", "cents": 500, "note": ""}, "port": "main", "output": {"refund_id": "r1"}}]
        })
    );
    passes(&kind.manifest().unwrap());
}

/// A kind's timeout and its connection are stated beside its handler, and what is not stated is left out.
///
/// Scenario: a kind is made with `timeout_seconds` and `connection`, and states no failure and no retry.
///
/// Expected behavior:
/// - its manifest holds the timeout and the connection as stated;
/// - it holds no `failures` and no `retry`;
/// - it passes the schema and the check.
#[test]
fn what_the_code_cannot_say_is_stated_beside_it_and_nothing_else() {
    let slow = effect("shop.slow@1", "Refund slowly.", crate::shop::refunds)
        .example(
            order(),
            Receipt {
                refund_id: "r1".to_owned(),
            },
        )
        .timeout_seconds(60)
        .connection(ConnectionField::Required);

    let stated = manifest_of(&slow);

    assert_eq!(
        (&stated["timeout_seconds"], &stated["connection"]),
        (&json!(60), &json!("required"))
    );
    assert_eq!((stated.get("failures"), stated.get("retry")), (None, None));
    passes(&slow.manifest().unwrap());
}

/// When the payment desk opens again.
#[derive(Serialize, JsonSchema)]
struct Window {
    /// The hour at which it opens, as `09:00`.
    #[serde(rename = "opensAt")]
    opens_at: String,
}

/// The payment desk is closed for the day.
const CLOSED: StatedFailure<Window> =
    StatedFailure::new("shop.closed", "The payment desk is closed for the day.");

/// Finds the payment desk closed.
async fn closes(_job: Job, config: Refund) -> Result<Receipt, Failed> {
    let message = format!("closed for {} until nine", config.order_id);
    let window = Window {
        opens_at: "09:00".to_owned(),
    };
    Err(CLOSED
        .failed_with(message, Retryable::Yes, &window)
        .retry_after(Duration::from_millis(60_500)))
}

/// A failure is stated with the schema of its details as they are written, and the handler gives one back with them.
///
/// Scenario: a kind states `shop.closed`, whose details name their field otherwise than the code, and its handler fails with it.
///
/// Expected behavior:
/// - the manifest states the failure with its description and the schema of its details, by the name that they are written with;
/// - it passes the schema and the check;
/// - the handler's failure holds the error type, the message, that another attempt could help, the details as written, and the wait.
#[test]
fn a_failure_is_stated_with_the_schema_of_its_details() {
    let kind = effect("shop.close@1", "Find the payment desk closed.", closes)
        .example(
            order(),
            Receipt {
                refund_id: "r1".to_owned(),
            },
        )
        .failure(&CLOSED);

    let stated = manifest_of(&kind);
    let failed = crate::shop::ready(kind.call(Job::new("k1"), order())).unwrap_err();

    assert_eq!(
        stated["failures"],
        json!({"shop.closed": {
            "description": "The payment desk is closed for the day.",
            "details": {
                "type": "object",
                "properties": {"opensAt": {"type": "string", "description": "The hour at which it opens, as `09:00`."}},
                "required": ["opensAt"],
                "description": "When the payment desk opens again."
            }
        }})
    );
    passes(&kind.manifest().unwrap());
    assert_eq!(
        (failed.error_type(), failed.message(), failed.retryable()),
        ("shop.closed", "closed for o1 until nine", Retryable::Yes)
    );
    assert_eq!(
        (failed.details(), failed.wait()),
        (
            Some(&json!({"opensAt": "09:00"})),
            Some(Duration::from_millis(60_500))
        )
    );
}

/// The counts that the desk kept, by their bytes, which JSON writes no key of.
#[derive(Serialize, JsonSchema)]
struct Tally {
    /// The counts.
    counts: std::collections::BTreeMap<Vec<u8>, u32>,
}

/// The payment desk lost count.
const LOST: StatedFailure<Tally> = StatedFailure::new("shop.lost", "The payment desk lost count.");

/// A failure whose details serde cannot write holds none, and says what serde said.
///
/// Scenario: a failure is made with details whose map is keyed by bytes, and another with details that serde writes.
///
/// Expected behavior:
/// - the first holds no details, and says that a key must be a string;
/// - the second says nothing of the kind.
#[test]
fn a_failure_whose_details_cannot_be_written_says_why() {
    let tally = Tally {
        counts: std::collections::BTreeMap::from([(vec![1], 2)]),
    };
    let window = Window {
        opens_at: "09:00".to_owned(),
    };

    let unwritten = LOST.failed_with("lost count", Retryable::No, &tally);
    let written = CLOSED.failed_with("closed", Retryable::No, &window);

    assert_eq!(
        (unwritten.details(), unwritten.unwritten()),
        (None, Some("key must be a string"))
    );
    assert_eq!(written.unwritten(), None);
}

/// Where a parcel goes.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Address {
    /// The city.
    city: String,
}

/// What a parcel takes: where it goes, and the courier's key.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Parcel {
    /// Where the parcel goes.
    #[schemars(transform = kinegraph_sdk::takes::expression)]
    to: Address,
    /// The courier's key.
    #[schemars(transform = kinegraph_sdk::takes::secret)]
    key: String,
}

/// Sends a parcel.
async fn sends(job: Job, _config: Parcel) -> Result<Receipt, Failed> {
    Ok(Receipt {
        refund_id: job.key().to_owned(),
    })
}

/// Each position says what it takes, and a schema that names another type holds it, so that it stands whole.
///
/// Scenario: a kind takes a parcel, whose address is a type of its own that takes an expression, and whose key takes a secret.
///
/// Expected behavior:
/// - the address is a reference into the configuration's own `$defs`, marked `expression`, and its type is described there, with no title;
/// - the key is marked `secret`;
/// - the manifest passes the schema and the check, which resolves the reference inside it.
#[test]
fn each_position_says_what_it_takes_and_its_schema_stands_whole() {
    let kind = effect("shop.send@1", "Send a parcel.", sends).example(
        Parcel {
            to: Address {
                city: "Lyon".to_owned(),
            },
            key: "k".to_owned(),
        },
        Receipt {
            refund_id: "r".to_owned(),
        },
    );

    let stated = manifest_of(&kind);

    let config = &stated["config"];
    assert_eq!(
        config["properties"]["to"],
        json!({"$ref": "#/$defs/Address", "description": "Where the parcel goes.", "x-takes": "expression"})
    );
    assert_eq!(
        config["$defs"]["Address"],
        json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {"city": {"type": "string", "description": "The city."}},
            "required": ["city"],
            "description": "Where a parcel goes."
        })
    );
    assert_eq!(config["properties"]["key"]["x-takes"], json!("secret"));
    passes(&kind.manifest().unwrap());
}

/// The handler does its work for a job that a test makes, which carries its key and its trace.
///
/// Scenario: the example kind's handler is called with a job of the key `k1`, and a job is made under a trace.
///
/// Expected behavior:
/// - the handler gives the receipt of the key and the order;
/// - the job made under a trace gives its key and its trace, and one made without gives none.
#[test]
fn the_handler_does_its_work_for_a_job() {
    let given = crate::shop::ready(refund().call(Job::new("k1"), order()));

    let traced =
        Job::new("k2").with_trace("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01");
    assert_eq!(
        given,
        Ok(Receipt {
            refund_id: "k1/o1".to_owned()
        })
    );
    assert_eq!(
        (traced.key(), traced.trace(), Job::new("k3").trace()),
        (
            "k2",
            Some("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"),
            None
        )
    );
}

/// What a slip gives, with a note that serde reads as empty where it is left out and always writes.
#[derive(Serialize, Deserialize, JsonSchema)]
struct Slip {
    /// The slip's id.
    slip_id: String,
    /// A note, which serde always writes.
    #[serde(default)]
    note: String,
}

/// The payment desk is closed, with a slip.
const SLIPPED: StatedFailure<Slip> =
    StatedFailure::new("shop.slipped", "The payment desk gave a slip.");

/// Gives a slip.
async fn slips(_job: Job, _config: Refund) -> Result<Slip, Failed> {
    Ok(Slip {
        slip_id: "s".to_owned(),
        note: String::new(),
    })
}

/// The schemas of `main` and of a failure's details are of what serde writes, and the configuration's of what serde reads.
///
/// Scenario: a kind gives a slip whose note serde reads as empty where it is left out, which it always writes, and states a failure whose details are a slip.
///
/// Expected behavior:
/// - `main` and the details require the note, since serde always writes it;
/// - the configuration does not require `note`, which serde reads as empty where it is left out.
#[test]
fn what_is_given_is_described_as_serde_writes_it_and_what_is_taken_as_it_reads_it() {
    let kind = effect("shop.slip@1", "Give a slip.", slips)
        .example(
            order(),
            Slip {
                slip_id: "s".to_owned(),
                note: String::new(),
            },
        )
        .failure(&SLIPPED);

    let stated = manifest_of(&kind);

    assert_eq!(
        stated["ports"]["main"]["schema"]["required"],
        json!(["slip_id", "note"])
    );
    assert_eq!(
        stated["failures"]["shop.slipped"]["details"]["required"],
        json!(["slip_id", "note"])
    );
    assert_eq!(stated["config"]["required"], json!(["order_id", "cents"]));
    passes(&kind.manifest().unwrap());
}
