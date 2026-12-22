// SPDX-License-Identifier: Apache-2.0
//! An effect's firing as it starts (machine §5.2, types §2.5): its configuration worked out and held to its kind's `config`, the `run` of its first attempt, and what a start refuses of an effect.

use std::num::NonZeroU32;

use graphs::{EngineErrorType, ErrorType, Name};
use kinegraph_machine::{
    KindSchema, NotApplied, NotCarriedOut, Step, attempt_key, job_key, root_tag,
};
use runs::{Attempt, Command, Firing, OpenJob, Reached, RunId, State, Status};
use serde_json::{Map, Value, json};

use crate::{graph_beside, now, started, step};

/// Returns the manifest of the effect `shop.refund`: `order_id`, `cents` and `note` take expressions, `a/b~c` an expression of any type, and `shape` a schema, which states the `detail` that `main` emits; `order_id` is required; `main` emits an object with a text `refund_id`; it states `shop.busy`, with no `details`, and `shop.refused`, whose `details` hold a text `reason`; and it tries its work three times, the second a second and a half after the first.
pub(crate) fn refund() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.refund",
        "version": "1",
        "shape": "effect",
        "description": "Refund an order.",
        "config": {
            "type": "object",
            "properties": {
                "order_id": {"type": "string", "x-takes": "expression"},
                "cents": {"type": "integer", "minimum": 1, "x-takes": "expression"},
                "note": {"type": "string", "x-takes": "expression"},
                "a/b~c": {"x-takes": "expression"},
                "shape": {"type": "object"}
            },
            "required": ["order_id"],
            "additionalProperties": false
        },
        "ports": {"main": {"schema": {
            "type": "object",
            "properties": {"refund_id": {"type": "string"}, "detail": {"x-stated-by": "shape"}},
            "required": ["refund_id"]
        }}},
        "failures": {
            "shop.busy": {"description": "The desk is closed."},
            "shop.refused": {
                "description": "The desk refused the refund.",
                "details": {
                    "type": "object",
                    "properties": {"reason": {"type": "string"}},
                    "required": ["reason"]
                }
            }
        },
        "retry": {"attempts": 3, "first_seconds": 1.5, "factor": 2}
    })
}

/// Returns a document of a start, the effect `refund` of `shop.refund@1` after it, whose node writes `with` and whatever `more` holds beside it, and a transform `after` after `refund`.
pub(crate) fn refunding(with: &Value, more: &Value) -> Value {
    let mut refund = json!({"id": "refund", "kind": "shop.refund@1", "with": with});
    if let (Some(node), Some(more)) = (refund.as_object_mut(), more.as_object()) {
        node.extend(more.clone());
    }
    json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            refund,
            {"id": "after", "kind": "transform@1", "with": {"value": {"$expr": "steps.refund.output"}}}
        ],
        "edges": [{"from": "start", "to": "refund"}, {"from": "refund", "to": "after"}]
    })
}

/// Returns the firing of `node` under the root tag.
pub(crate) fn firing(node: &str) -> Firing {
    Firing {
        node: Name(node.to_owned()),
        tag: root_tag(),
    }
}

/// Returns the phase, with what it holds, that the firing of `node` has reached in the run of `state`.
pub(crate) fn reached<'s>(state: &'s State, node: &str) -> &'s Reached {
    &state.firings[&firing(node)]
}

/// Returns the attempts that `step` asks `run` for, in order.
pub(crate) fn runs(step: &Step) -> Vec<&Attempt> {
    (step.commands.iter())
        .filter_map(|command| match command {
            Command::Run(attempt) => Some(attempt),
            Command::SetTimer { key: _, at: _ } | Command::Finish { key: _, ended: _ } => None,
        })
        .collect()
}

/// Returns the error type and the `details` of the error that the firing of `node` failed with in the run of `state`.
pub(crate) fn failed_with(state: &State, node: &str) -> (ErrorType, Option<Map<String, Value>>) {
    let reached = reached(state, node);
    let Reached::Failed { error } = reached else {
        panic!("`{node}` has not failed: it has reached {reached:?}");
    };
    (error.error_type.clone(), error.details.clone())
}

/// An effect's firing asks for its first attempt with its configuration worked out over what its node reads, and keeps that configuration with its open job (machine §3, §5.2, §7).
///
/// Scenario: a run of `refunding` starts with the input `{"order": "o1", "cents": 250}`. The node writes `order_id` as `input.order`, `cents` as `input.cents`, `note` as `"late"`, `a/b~c` as `input.none`, which gives no value, and `shape` as the literal `{"type": "string"}`; and `timeout_seconds` 30.
///
/// Expected behavior:
/// - the step asks one `run`, under the key of attempt 1 of the job of `refund`'s firing, of `refund` under the root tag, of `shop.refund` at version `1`, given `{"cents": 250, "note": "late", "order_id": "o1", "shape": {"type": "string"}}`, with no secret, 30 seconds and not before the step's instant;
/// - `refund` is running, and its job is open with attempt 1 and that configuration;
/// - the run stays open, and `after` is pending.
#[test]
fn an_effect_asks_for_its_first_attempt_with_its_configuration_worked_out() {
    let with = json!({
        "order_id": {"$expr": "input.order"},
        "cents": {"$expr": "input.cents"},
        "note": {"$expr": "\"late\""},
        "a/b~c": {"$expr": "input.none"},
        "shape": {"type": "string"}
    });
    let graph = graph_beside(
        &refunding(&with, &json!({"timeout_seconds": 30})),
        &[refund()],
    );
    let made = step(
        &graph,
        None,
        &started("start", json!({"order": "o1", "cents": 250})),
    )
    .unwrap();
    let job = job_key(
        &RunId("r1".to_owned()),
        &Name("refund".to_owned()),
        &root_tag(),
    );
    let config =
        json!({"cents": 250, "note": "late", "order_id": "o1", "shape": {"type": "string"}});
    let Value::Object(config) = config else {
        panic!("an object");
    };
    assert_eq!(
        made.commands,
        vec![Command::Run(Attempt {
            key: attempt_key(&job, NonZeroU32::MIN),
            job: job.clone(),
            attempt: NonZeroU32::MIN,
            node: Name("refund".to_owned()),
            tag: root_tag(),
            kind: graphs::KindName("shop.refund".to_owned()),
            version: graphs::KindVersion("1".to_owned()),
            config: config.clone(),
            secrets: Vec::new(),
            timeout_seconds: NonZeroU32::new(30).unwrap(),
            not_before: now(),
        })]
    );
    assert_eq!(reached(&made.state, "refund"), &Reached::Running);
    assert_eq!(
        made.state.jobs.get(&job),
        Some(&OpenJob {
            firing: firing("refund"),
            attempt: NonZeroU32::MIN,
            config,
            secrets: Vec::new(),
        })
    );
    assert_eq!(made.state.status, Status::Running);
    assert_eq!(reached(&made.state, "after"), &Reached::Pending);
}

/// An effect whose configuration cannot be worked out, or does not pass its kind's `config` once it is, fails its firing before any attempt is asked for (machine §5.2, types §2.5, errors §3.1).
///
/// Scenario: four runs of `refunding`, with the input `{"order": "o1", "cents": "ten"}`: one whose `a/b~c` is `$number("x")`, which fails as it runs; one whose `cents` is `input.cents`, a text where `config` takes an integer; one whose `order_id`, which `config` requires, is `input.none`, which gives no value, so that the field is left out; and one with both of the last two, which leaves two keywords unmet.
///
/// Expected behavior:
/// - the first fails with `expression.failed` at `/nodes/1/with/a~1b~0c`, the field's name written as RFC 6901 writes a token;
/// - the second with `config.violated`, whose `details` are `{"at": "/cents", "expected": "\"type\": \"integer\"", "found": "string"}`;
/// - the third with `config.violated` at `/order_id`, expecting `"required": ["order_id"]`, with `missing` found;
/// - the fourth with the violation of the second, at `/cents`, which comes first in the validator's order, before `/order_id`;
/// - in each, no `run` is asked for, no job is open, and the run fails with `run.unanswered_failure`.
#[test]
fn an_effect_whose_configuration_cannot_be_worked_out_or_does_not_pass_fails_before_any_attempt() {
    let cases = [
        (
            "an expression that fails",
            json!({"order_id": {"$expr": "input.order"}, "a/b~c": {"$expr": "$number(\"x\")"}}),
            EngineErrorType::ExpressionFailed,
            json!({"position": "/nodes/1/with/a~1b~0c"}),
        ),
        (
            "a text where an integer is taken",
            json!({"order_id": {"$expr": "input.order"}, "cents": {"$expr": "input.cents"}}),
            EngineErrorType::ConfigViolated,
            json!({"at": "/cents", "expected": "\"type\": \"integer\"", "found": "string"}),
        ),
        (
            "a required field left out",
            json!({"order_id": {"$expr": "input.none"}}),
            EngineErrorType::ConfigViolated,
            json!({"at": "/order_id", "expected": "\"required\": [\"order_id\"]", "found": "missing"}),
        ),
        (
            "two keywords unmet",
            json!({"order_id": {"$expr": "input.none"}, "cents": {"$expr": "input.cents"}}),
            EngineErrorType::ConfigViolated,
            json!({"at": "/cents", "expected": "\"type\": \"integer\"", "found": "string"}),
        ),
    ];
    for (case, with, error_type, details) in cases {
        let graph = graph_beside(&refunding(&with, &json!({})), &[refund()]);
        let made = step(
            &graph,
            None,
            &started("start", json!({"order": "o1", "cents": "ten"})),
        )
        .unwrap();
        let (failed, held) = failed_with(&made.state, "refund");
        assert_eq!(EngineErrorType::of(&failed), Some(error_type), "{case}");
        assert_eq!(held.as_ref(), details.as_object(), "{case}");
        assert_eq!(runs(&made), Vec::<&Attempt>::new(), "{case}");
        assert!(made.state.jobs.is_empty(), "{case}");
        assert_eq!(made.state.status, Status::Failed, "{case}");
    }
}

/// A field that the check gives as an object or a list, where a literal part stands beside an expression in it, is worked out as a transform's value is: each expression in it gives its value at its own position, a member or an item that gives none is left out, and a read inside it that the start refuses is refused at its own position (machine §5.2, §5.3, types §2.6).
///
/// Scenario: `shop.refund`'s `config` also takes `headers`, an object, and `tags`, a list, each an expression at any position. Runs start with `{"order": "o9", "tag": "t1"}` of a node that writes `order_id: "o1"` and: `headers` as `{"x-order": input.order}` and `tags` as `[input.tag]`; then `headers` as `{"x-order": input.none, "accept": "json"}` and `tags` as `[input.none, input.tag]`; then `headers` as `{"x-order": secrets.k}`.
///
/// Expected behavior:
/// - the first asks a `run` given `{"headers": {"x-order": "o9"}, "order_id": "o1", "tags": ["t1"]}`;
/// - the second a `run` given `{"headers": {"accept": "json"}, "order_id": "o1", "tags": ["t1"]}`;
/// - the third start is refused with `Source` at `/nodes/1/with/headers/x-order`, reading `secrets`.
#[test]
fn a_configuration_s_object_or_list_is_worked_out_at_each_position_inside_it() {
    let mut manifest = refund();
    let properties = &mut manifest["config"]["properties"];
    properties["headers"] = json!({"type": "object", "x-takes": "expression"});
    properties["tags"] = json!({"type": "array", "x-takes": "expression"});
    let input = json!({"order": "o9", "tag": "t1"});
    let started_with = |with: Value| {
        let graph = graph_beside(
            &refunding(&with, &json!({})),
            std::slice::from_ref(&manifest),
        );
        step(&graph, None, &started("start", input.clone()))
    };
    let config = |with: Value| match started_with(with).unwrap().commands.as_slice() {
        [Command::Run(attempt)] => Value::Object(attempt.config.clone()),
        commands => panic!("one run, not {commands:?}"),
    };
    let order = json!({"$expr": "input.order"});
    let tag = json!({"$expr": "input.tag"});
    let none = json!({"$expr": "input.none"});
    assert_eq!(
        config(json!({"order_id": "o1", "headers": {"x-order": order}, "tags": [tag]})),
        json!({"headers": {"x-order": "o9"}, "order_id": "o1", "tags": ["t1"]})
    );
    let left_out = json!({
        "order_id": "o1",
        "headers": {"x-order": none, "accept": "json"},
        "tags": [none, tag]
    });
    assert_eq!(
        config(left_out),
        json!({"headers": {"accept": "json"}, "order_id": "o1", "tags": ["t1"]})
    );
    let secret = json!({"order_id": "o1", "headers": {"x-order": {"$expr": "secrets.k"}}});
    assert_eq!(
        started_with(secret).err(),
        Some(NotApplied::NotCarriedOut(vec![NotCarriedOut::Source {
            position: "/nodes/1/with/headers/x-order".parse().unwrap(),
            source: "secrets".to_owned(),
        }]))
    );
}

/// The position of an expression of a configuration is built from its node's place and its field's name, and names that expression in the document (errors §3.1).
///
/// Scenario: documents of `refunding` whose `a/b~c` is `$number("x")`, and whose `refund` node stands first, second or third in `nodes`; each run starts, and the expression fails.
///
/// Expected behavior:
/// - the position in each failure's `details`, read in the document as a JSON Pointer, gives that expression, `{"$expr": "$number(\"x\")"}`.
#[test]
fn a_configuration_s_position_names_its_expression_in_the_document() {
    let expression = json!({"$expr": "$number(\"x\")"});
    for place in 0..3 {
        let mut document = refunding(
            &json!({"order_id": {"$expr": "input.order"}, "a/b~c": expression}),
            &json!({}),
        );
        if let Some(nodes) = document["nodes"].as_array_mut() {
            let refund = nodes.remove(1);
            nodes.insert(place, refund);
        }
        let graph = graph_beside(&document, &[refund()]);
        let made = step(&graph, None, &started("start", json!({}))).unwrap();
        let (_, details) = failed_with(&made.state, "refund");
        let position = details.unwrap()["position"].as_str().unwrap().to_owned();
        assert_eq!(document.pointer(&position), Some(&expression));
    }
}

/// A start is refused where an effect holds what this build does not carry out: an expression of its configuration that reads what its node is given no value of, `exhausted: hold`, and each schema of its kind that the validator cannot read; each is named in one sentence (machine §5.3, types §2.5). The check reads a kind's `config` with the validator and refuses one that it cannot read, so no checked graph gives this test one.
///
/// Scenario: a run of `refunding` whose `cents` reads `secrets.k`, and that says `exhausted: hold`, of a kind whose schema of `main` and `details` of `shop.refused` each hold a reference that resolves nowhere.
///
/// Expected behavior:
/// - the start is refused with: `Source` at `/nodes/1/with/cents`, reading `secrets`; `Hold` of `refund`; and `Schema` of `refund`, for `main` and the `details` of `shop.refused`, in that order;
/// - the refusal says them in one sentence.
#[test]
fn an_effect_is_refused_where_this_build_does_not_carry_it_out() {
    let mut manifest = refund();
    let nowhere = json!({"$ref": "#/$defs/nowhere"});
    manifest["ports"]["main"]["schema"]["properties"]["refund_id"] = nowhere.clone();
    manifest["failures"]["shop.refused"]["details"]["properties"]["reason"] = nowhere;
    let with = json!({
        "order_id": {"$expr": "\"o1\""},
        "cents": {"$expr": "secrets.k"}
    });
    let graph = graph_beside(
        &refunding(&with, &json!({"retry": {"exhausted": "hold"}})),
        &[manifest],
    );
    let refused = step(&graph, None, &started("start", json!({}))).err();
    let node = Name("refund".to_owned());
    let schema = |schema| NotCarriedOut::Schema {
        node: node.clone(),
        schema,
    };
    assert_eq!(
        refused,
        Some(NotApplied::NotCarriedOut(vec![
            NotCarriedOut::Source {
                position: "/nodes/1/with/cents".parse().unwrap(),
                source: "secrets".to_owned(),
            },
            NotCarriedOut::Hold { node: node.clone() },
            schema(KindSchema::Main),
            schema(KindSchema::Details {
                error_type: ErrorType("shop.refused".to_owned()),
            }),
        ]))
    );
    assert_eq!(
        refused.map(|refused| refused.to_string()).as_deref(),
        Some(
            "The run is not started, since its graph holds what this build does not carry out: \
             the expression at `/nodes/1/with/cents`, which reads `secrets`; \
             `exhausted: hold` of the node `refund`; \
             the schema of `main` of the node `refund`, which is not read; \
             the schema of the `details` of `shop.refused` of the kind of the node `refund`, which is not read."
        )
    );
}

/// A step's commands come in the order of the document's nodes, whichever pass made each node ready: an effect's `run` among a wait's `set_timer` and another effect's `run` (machine §6).
///
/// Scenario: a document of a start, then the effect `first`, after a transform `t`; the effect `second` and the wait `w`, after the start; and `t`, after the start, written last. The run starts.
///
/// Expected behavior:
/// - `first` becomes ready in a later pass than `second` and `w`, once `t` has settled;
/// - the step asks `run` of `first`, `run` of `second` and `set_timer` of `w`, in that order.
#[test]
fn an_effect_s_run_comes_in_the_document_s_order() {
    let effect = |id: &str| json!({"id": id, "kind": "shop.refund@1", "with": {"order_id": {"$expr": "\"o1\""}}});
    let document = json!({
        "kinegraph": 1,
        "name": "ordered",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            effect("first"),
            effect("second"),
            {"id": "w", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "t", "kind": "transform@1", "with": {"value": 1}}
        ],
        "edges": [
            {"from": "t", "to": "first"},
            {"from": "start", "to": "second"},
            {"from": "start", "to": "w"},
            {"from": "start", "to": "t"}
        ]
    });
    let graph = graph_beside(&document, &[refund()]);
    let made = step(&graph, None, &started("start", json!({}))).unwrap();
    let asked: Vec<String> = (made.commands.iter())
        .map(|command| match command {
            Command::Run(attempt) => format!("run {}", attempt.node.0),
            Command::SetTimer { key: _, at: _ } => "set_timer".to_owned(),
            Command::Finish { key: _, ended: _ } => "finish".to_owned(),
        })
        .collect();
    assert_eq!(asked, ["run first", "run second", "set_timer"]);
}
