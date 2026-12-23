// SPDX-License-Identifier: Apache-2.0
//! What the rehearsal's tests rehearse: the scenarios of the suite, each once and by its name, of the thin workflow, alone or with a node of another kind that it never reaches, a document of two waits or one of three, or one of a transform that reads the run's space, beside the manifest of `shop.refund` with two examples, after another kind's, or with none; and readers of what a rehearsal gives.

use kinegraph_rehearsal::{NotRead, NotRehearsed, rehearse};
use kinegraph_rehearsals::Rehearsed;
use serde_json::{Value, json};

use crate::{Beside, Fitted, fit, read};

/// The instant at which a run starts where a scenario names none (scenario §1).
pub(super) const START: &str = "2000-01-01T00:00:00Z";

/// One scenario that the rehearsal's tests rehearse: the name by which a test takes it, its document, whether the manifest of `shop.refund` beside it holds an example, and the scenario's own members.
pub(super) struct Rehearsal {
    /// The name by which a test takes it.
    pub(super) name: &'static str,
    /// Its document.
    document: Document,
    /// Whether the manifest of `shop.refund` beside it holds an example.
    example: Example,
    /// The scenario's own members, beside its name and its document.
    more: Value,
}

impl Rehearsal {
    /// Returns the scenario read and fitted to its document.
    #[cfg(test)]
    pub(super) fn fitted(&self) -> Fitted {
        let document = match self.document {
            Document::Thin => thin(),
            Document::ThinAndCancel => thin_and_cancel(),
            Document::Waits(b_seconds, a_seconds, guarded) => waits(b_seconds, a_seconds, guarded),
            Document::Chained => chained(),
            Document::Here => here(),
        };
        fitted_to(&document, self.example, &scenario(&self.more))
    }
}

/// A document that the rehearsal's tests rehearse.
#[derive(Clone, Copy)]
enum Document {
    /// The thin workflow ([`thin`]).
    Thin,
    /// The thin workflow, with a node of `shop.cancel` that it never reaches ([`thin_and_cancel`]).
    ThinAndCancel,
    /// A start and two waits after it, `b` and then `a` ([`waits`]).
    Waits(u32, u32, Guarded),
    /// A start, two waits one after the other, and a third wait after the start ([`chained`]).
    Chained,
    /// A start and a transform that reads the run's space ([`here`]).
    Here,
}

/// Returns every scenario that the rehearsal's tests rehearse, each once.
#[cfg(test)]
pub(super) fn suite() -> Vec<Rehearsal> {
    [
        ending(),
        left_out(),
        answering(),
        ordering(),
        not_carried_out(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Returns the scenario named `name` of `document`, beside the manifest of `shop.refund` with an example where `example` says so, with `more`'s members.
#[cfg(test)]
fn rehearsal(name: &'static str, document: Document, example: Example, more: Value) -> Rehearsal {
    Rehearsal {
        name,
        document,
        example,
        more,
    }
}

/// Returns the scenarios of how a run of `thin` ends, or its start is refused.
#[cfg(test)]
fn ending() -> Vec<Rehearsal> {
    let thin = |name, more| rehearsal(name, Document::Thin, Example::None, more);
    vec![
        thin("small", json!({"event": {"cents": 5}})),
        thin(
            "small, at an instant",
            json!({"at": "2026-12-21T09:30:00+00:00", "event": {"cents": 5}}),
        ),
        thin(
            "small, expecting completed",
            json!({"event": {"cents": 5}, "expect": {"status": "completed"}}),
        ),
        thin(
            "small, expecting failed",
            json!({"event": {"cents": 5}, "expect": {"status": "failed"}}),
        ),
        thin(
            "no event, expecting completed",
            json!({"expect": {"status": "completed"}}),
        ),
    ]
}

/// Returns the scenarios of what a run's space and event are, where a scenario names them and where it leaves them out.
#[cfg(test)]
fn left_out() -> Vec<Rehearsal> {
    vec![
        rehearsal(
            "a space named",
            Document::Here,
            Example::None,
            json!({"space": "shop"}),
        ),
        rehearsal(
            "no space and no event",
            Document::Here,
            Example::None,
            json!({}),
        ),
    ]
}

/// Returns the scenarios of how `thin`'s `refund` is answered: by its stand-in, its kind's example, or neither.
#[cfg(test)]
fn answering() -> Vec<Rehearsal> {
    let refund = |name, stand_in| {
        rehearsal(
            name,
            Document::Thin,
            Example::None,
            json!({"event": {"cents": 500}, "stand_ins": {"refund": stand_in}}),
        )
    };
    let big = json!({"event": {"cents": 500}, "expect": {"status": "failed"}});
    vec![
        refund(
            "busy, then an output",
            json!({"attempts": [busy(), {"output": {"refund_id": "r1"}}]}),
        ),
        refund(
            "refused, then busy",
            json!({"attempts": [refused(), busy()]}),
        ),
        refund("busy, one answer", busy()),
        refund("an error that the engine makes", json!({"error": made()})),
        rehearsal(
            "big, with an example, expecting failed",
            Document::ThinAndCancel,
            Example::Given,
            big.clone(),
        ),
        rehearsal(
            "big, with no example, expecting failed",
            Document::Thin,
            Example::None,
            big,
        ),
    ]
}

/// Returns the scenarios of the order in which what is owed is due.
#[cfg(test)]
fn ordering() -> Vec<Rehearsal> {
    let waits = |name, b_seconds, a_seconds| {
        rehearsal(
            name,
            Document::Waits(b_seconds, a_seconds, Guarded::No),
            Example::None,
            json!({}),
        )
    };
    vec![
        waits("a sooner", 60, 30),
        waits("both at one instant", 60, 60),
        rehearsal(
            "both at one instant, owed apart",
            Document::Chained,
            Example::None,
            json!({}),
        ),
    ]
}

/// Returns the scenarios of what this build does not carry out, of an expectation of `tokens` that holds no entry, and of a start that is refused beside what is not carried out.
#[cfg(test)]
fn not_carried_out() -> Vec<Rehearsal> {
    vec![
        rehearsal(
            "a guard, two arrivals and a token",
            Document::Waits(60, 60, Guarded::Yes),
            Example::None,
            json!({
                "arrivals": [{"stop": {}}, {"after_seconds": 5, "stop": {}}],
                "expect": {"tokens": [{"node": "a"}]}
            }),
        ),
        rehearsal(
            "no token expected",
            Document::Waits(60, 60, Guarded::No),
            Example::None,
            json!({"expect": {"tokens": []}}),
        ),
        rehearsal(
            "no event, an arrival and a token",
            Document::Thin,
            Example::None,
            json!({"arrivals": [{"stop": {}}], "expect": {"tokens": [{"node": "shape"}]}}),
        ),
    ]
}

/// Returns the scenario of the suite named `name`, fitted to its document.
#[cfg(test)]
pub(super) fn fitted(name: &str) -> Fitted {
    let suite = suite();
    let found = suite.iter().find(|rehearsal| rehearsal.name == name);
    found.unwrap().fitted()
}

/// Returns what rehearsing the scenario of the suite named `name` gives.
#[cfg(test)]
pub(super) fn rehearsed(name: &str) -> Result<Rehearsed, NotRehearsed> {
    rehearse(&fitted(name))
}

/// Returns the stand-in's answer `shop.busy`, which says that another attempt could help.
#[cfg(test)]
pub(super) fn busy() -> Value {
    json!({"error": {"type": "shop.busy", "message": "The desk is closed.", "retryable": true}})
}

/// Returns the stand-in's answer `shop.refused`, with its reason, which says that another attempt could help.
#[cfg(test)]
pub(super) fn refused() -> Value {
    json!({"error": {
        "type": "shop.refused",
        "message": "The desk refused the refund.",
        "retryable": true,
        "details": {"reason": "late"}
    }})
}

/// Returns the error `failure.violated`, of a type with which the engine fails an attempt, whose details are a violation, saying that no other attempt could help.
#[cfg(test)]
pub(super) fn made() -> Value {
    json!({
        "type": "failure.violated",
        "message": "m",
        "retryable": false,
        "details": {"at": "/a", "expected": "a text", "found": "number"}
    })
}

/// Returns the manifest of the effect `shop.refund`, as the reader's tests have it, with its retry, 3 attempts and a first wait of 1.5 seconds that doubles, and where `example` says so with two examples, whose outputs hold the `refund_id` `r0` and then `r9`.
#[cfg(test)]
fn refund(example: Example) -> Value {
    let mut manifest = crate::refund();
    if let Some(fields) = manifest.as_object_mut() {
        fields.insert(
            "retry".to_owned(),
            json!({"attempts": 3, "first_seconds": 1.5, "factor": 2}),
        );
        if let Example::Given = example {
            fields.insert(
                "examples".to_owned(),
                json!([
                    {"with": {"order_id": "o1"}, "port": "main", "output": {"refund_id": "r0"}},
                    {"with": {"order_id": "o9"}, "port": "main", "output": {"refund_id": "r9"}}
                ]),
            );
        }
    }
    manifest
}

/// Returns the text of the document `thin`, the thin workflow: a start; a transform `shape` that reads the input's `cents`; a switch `route` that makes `big` active where they are more than 100, and else its default `small`; the effect `refund` of `shop.refund@1` on `big`; and the wait `pause` of 30 days on `small`. The run's output is `{"done": true}`, and its input holds `cents`.
#[cfg(test)]
fn thin() -> String {
    json!({
        "kinegraph": 1,
        "name": "thin",
        "input_schema": {"type": "object", "required": ["cents"]},
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "shape", "kind": "transform@1", "with": {"value": {"cents": {"$expr": "input.cents"}}}},
            {"id": "route", "kind": "switch@1", "with": {
                "cases": [{"port": "big", "when": {"$expr": "steps.shape.output.value.cents > 100"}}],
                "default_port": "small"
            }},
            {"id": "refund", "kind": "shop.refund@1", "with": {"order_id": "o1"}},
            {"id": "pause", "kind": "wait@1", "with": {"duration_seconds": 2_592_000}}
        ],
        "edges": [
            {"from": "start", "to": "shape"},
            {"from": "shape", "to": "route"},
            {"from": "route", "port": "big", "to": "refund"},
            {"from": "route", "port": "small", "to": "pause"}
        ],
        "output": {"done": true}
    })
    .to_string()
}

/// Returns the text of the thin workflow ([`thin`]) with one more case of its switch, `never`, which is never made active, and the effect `cancel` of `shop.cancel@1` on it. So the revision holds the manifest of `shop.cancel` before that of `shop.refund`, by their kinds' order.
#[cfg(test)]
fn thin_and_cancel() -> String {
    let mut document: Value = serde_json::from_str(&thin()).unwrap();
    if let Some(nodes) = document["nodes"].as_array_mut() {
        nodes.push(json!({"id": "cancel", "kind": "shop.cancel@1", "with": {"order_id": "o1"}}));
    }
    if let Some(cases) = document["nodes"][2]["with"]["cases"].as_array_mut() {
        cases.push(json!({"port": "never", "when": {"$expr": "false"}}));
    }
    if let Some(edges) = document["edges"].as_array_mut() {
        edges.push(json!({"from": "route", "port": "never", "to": "cancel"}));
    }
    document.to_string()
}

/// Returns the text of a document of a start and the transform `here` after it, whose `value` is the run's space, with the output `{"done": true}` and no `input_schema`.
#[cfg(test)]
fn here() -> String {
    json!({
        "kinegraph": 1,
        "name": "here",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "here", "kind": "transform@1", "with": {"value": {"$expr": "space"}}}
        ],
        "edges": [{"from": "start", "to": "here"}],
        "output": {"done": true}
    })
    .to_string()
}

/// Returns the text of a document of a start and two waits after it, `b` of `b_seconds` and then `a` of `a_seconds`, in that order in its nodes and in its edges, so that the document's order is not the order of their ids; the edge from the start to `a` holds a guard where `guarded` says so, and the output is `{"done": true}`.
#[cfg(test)]
fn waits(b_seconds: u32, a_seconds: u32, guarded: Guarded) -> String {
    let mut to_a = json!({"from": "start", "to": "a"});
    if let (Guarded::Yes, Some(edge)) = (guarded, to_a.as_object_mut()) {
        edge.insert("when".to_owned(), json!({"$expr": "true"}));
    }
    let edges = vec![json!({"from": "start", "to": "b"}), to_a];
    json!({
        "kinegraph": 1,
        "name": "waits",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "b", "kind": "wait@1", "with": {"duration_seconds": b_seconds}},
            {"id": "a", "kind": "wait@1", "with": {"duration_seconds": a_seconds}}
        ],
        "edges": edges,
        "output": {"done": true}
    })
    .to_string()
}

/// Returns the manifest of the effect `shop.cancel`: `shop.refund`'s as the reader's tests have it, under another name, with an example whose output holds the `refund_id` `c0`, which `shop.refund`'s port takes too.
#[cfg(test)]
fn cancel() -> Value {
    let mut manifest = crate::refund();
    if let Some(fields) = manifest.as_object_mut() {
        fields.insert("kind".to_owned(), json!("shop.cancel"));
        fields.insert(
            "examples".to_owned(),
            json!([{"with": {"order_id": "o1"}, "port": "main", "output": {"refund_id": "c0"}}]),
        );
    }
    manifest
}

/// Whether the manifest of `shop.refund` holds an example.
#[derive(Clone, Copy)]
enum Example {
    /// It holds two, whose outputs hold the `refund_id` `r0` and then `r9`, and the manifest of `shop.cancel`, with an example of its own, stands before it in the lock file and in the revision of a document that names both.
    Given,
    /// It holds none.
    None,
}

/// Returns the text of a document of a start, the wait `x` of 30 seconds after it and the wait `y` of 30 seconds after `x`, and the wait `z` of 60 seconds after the start, with the output `{"done": true}`. So `z`, owed at the start, and `y`, owed 30 seconds later, are due at one instant, and `y`'s id is the lesser.
#[cfg(test)]
fn chained() -> String {
    json!({
        "kinegraph": 1,
        "name": "chained",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "x", "kind": "wait@1", "with": {"duration_seconds": 30}},
            {"id": "y", "kind": "wait@1", "with": {"duration_seconds": 30}},
            {"id": "z", "kind": "wait@1", "with": {"duration_seconds": 60}}
        ],
        "edges": [
            {"from": "start", "to": "x"},
            {"from": "x", "to": "y"},
            {"from": "start", "to": "z"}
        ],
        "output": {"done": true}
    })
    .to_string()
}

/// Whether the edge from the start to `a` of [`waits`] holds a guard.
#[derive(Clone, Copy)]
enum Guarded {
    /// It holds the guard `true`.
    Yes,
    /// It holds none.
    No,
}

/// Returns a scenario named `a rehearsal` of the document at `returns.json`, with `more`'s members beside its own.
#[cfg(test)]
fn scenario(more: &Value) -> Value {
    let mut scenario = json!({"scenario": 1, "name": "a rehearsal", "document": "returns.json"});
    if let (Some(fields), Some(more)) = (scenario.as_object_mut(), more.as_object()) {
        fields.extend(more.clone());
    }
    scenario
}

/// Returns `scenario` read and fitted to `document`, beside a lock file that holds `shop.refund`'s manifest, with its examples and after `shop.cancel`'s where `example` says so.
#[cfg(test)]
fn fitted_to(document: &str, example: Example, scenario: &Value) -> Fitted {
    let kinds = match example {
        Example::Given => json!([cancel(), refund(example)]),
        Example::None => json!([refund(example)]),
    };
    let lock_file = json!({"lock": 1, "kinds": kinds}).to_string();
    let fitted: Result<Fitted, NotRead> = read(&scenario.to_string()).and_then(|read| {
        fit(
            read,
            Beside {
                document: Some(document),
                lock_file: Some(&lock_file),
            },
        )
    });
    fitted.unwrap()
}

/// Returns the record of a rehearsal that stopped as `ended` or `unanswered`, as a value.
#[cfg(test)]
pub(super) fn record_of(rehearsed: &Rehearsed) -> Value {
    match rehearsed {
        Rehearsed::Ended {
            scenario: _,
            record,
            differences: _,
        }
        | Rehearsed::Unanswered {
            scenario: _,
            node: _,
            record,
            differences: _,
        } => serde_json::to_value(record).unwrap(),
        Rehearsed::Refused {
            scenario: _,
            refusal: _,
            differences: _,
        } => panic!("a refused start has no record"),
    }
}

/// Returns the attempts at `node`'s work that `record` holds, as values.
#[cfg(test)]
pub(super) fn attempts(record: &Value, node: &str) -> Vec<Value> {
    let firings = record["firings"].as_array().unwrap();
    let firing = firings
        .iter()
        .find(|firing| firing["node"] == node)
        .unwrap();
    firing["attempts"].as_array().unwrap().clone()
}

/// Returns the node and the port of each token that `record` holds, in its order.
#[cfg(test)]
pub(super) fn tokens(record: &Value) -> Vec<(String, String)> {
    (record["tokens"].as_array().unwrap().iter())
        .map(|token| {
            (
                token["node"].as_str().unwrap().to_owned(),
                token["port"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}
