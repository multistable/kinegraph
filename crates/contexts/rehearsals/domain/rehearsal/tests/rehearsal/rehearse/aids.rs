// SPDX-License-Identifier: Apache-2.0
//! What the rehearsal's tests rehearse: the scenarios of the suite, each once and by its name, of the documents of [`super::documents`], beside the manifests of `shop.pack` and of `shop.refund`, each with two examples, after another kind's, or with none; and readers of what a rehearsal gives.

mod arriving;
mod packing;

use std::num::NonZeroU32;

use kinegraph_rehearsal::{NotRead, NotRehearsed, rehearse};
use kinegraph_rehearsals::Rehearsed;
use serde_json::{Value, json};

use super::documents::{Document, Guarded};
use crate::{Beside, Fitted, fit, read};

#[cfg(test)]
pub(super) use self::packing::no_box;

/// The instant at which a run starts where a scenario names none (scenario §1).
pub(super) const START: &str = "2000-01-01T00:00:00Z";

/// Returns the most attempts that the retry of `shop.refund`'s manifest makes.
#[cfg(test)]
pub(super) fn most_attempts() -> u64 {
    crate::refund()["retry"]["attempts"].as_u64().unwrap()
}

/// One scenario that the rehearsal's tests rehearse: the name by which a test takes it, its document, whether the manifests beside it hold examples, and the scenario's own members.
pub(super) struct Rehearsal {
    /// The name by which a test takes it.
    pub(super) name: &'static str,
    /// Its document.
    document: Document,
    /// Whether the manifests of `shop.pack` and of `shop.refund` beside it hold examples.
    example: Example,
    /// The scenario's own members, beside its name and its document.
    more: Value,
}

impl Rehearsal {
    /// Returns the scenario read and fitted to its document.
    #[cfg(test)]
    pub(super) fn fitted(&self) -> Fitted {
        fitted_to(&self.document.text(), self.example, &scenario(&self.more))
    }
}

/// Returns every scenario of the suite, each once: the ones that a test takes by their names, and that law N1 is held over.
#[cfg(test)]
pub(super) fn suite() -> Vec<Rehearsal> {
    [
        ending(),
        left_out(),
        answering(),
        ordering(),
        expecting(),
        packing::closing(),
        packing::waiting(),
        arriving::answered(),
        arriving::beside_work(),
        not_carried_out(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Returns the scenario named `name` of `document`, beside the manifests of `shop.pack` and of `shop.refund`, with examples where `example` says so, with `more`'s members.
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
        refund("a worker that crashed", json!({"error": crashed()})),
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

/// Returns the scenarios of how a list of tokens is read against the record of a run of `thin` with 5 cents, whose tokens are the start's, `shape`'s `{"value": {"cents": 5}}`, `route`'s on `small` and `pause`'s.
#[cfg(test)]
fn expecting() -> Vec<Rehearsal> {
    let small = |name, expect| {
        rehearsal(
            name,
            Document::Thin,
            Example::None,
            json!({"event": {"cents": 5}, "expect": expect}),
        )
    };
    let cents = |cents| json!({"node": "shape", "holds": {"/value/cents": cents}});
    vec![
        small("an empty list of tokens", json!({"tokens": []})),
        small(
            "tokens in order",
            json!({"tokens": [{"node": "start"}, {"node": "route", "port": "small"}, {"node": "pause"}]}),
        ),
        small(
            "tokens out of order",
            json!({"tokens": [{"node": "pause"}, {"node": "shape"}]}),
        ),
        small(
            "a token missed, then one matched",
            json!({"tokens": [cents(json!(6)), {"node": "shape"}]}),
        ),
        small(
            "a status and a token missed",
            json!({"status": "failed", "tokens": [{"node": "refund"}]}),
        ),
        small(
            "a token on another port",
            json!({"tokens": [{"node": "route", "port": "big"}]}),
        ),
        small("cents written 5.0", json!({"tokens": [cents(json!(5.0))]})),
        small(
            "cents written as text",
            json!({"tokens": [cents(json!("5"))]}),
        ),
        small(
            "a pointer that leads nowhere",
            json!({"tokens": [{"node": "shape", "holds": {"/value/none": null}}]}),
        ),
    ]
}

/// Returns the scenarios of what this build does not carry out, and of a start that is refused beside what is not carried out.
#[cfg(test)]
fn not_carried_out() -> Vec<Rehearsal> {
    vec![
        rehearsal(
            "a guard, a receive, two arrivals and a token",
            Document::Waits(60, 60, Guarded::BesideReceive),
            Example::None,
            json!({
                "arrivals": [{"stop": {}}, {"after_seconds": 5, "stop": {}}],
                "expect": {"tokens": [{"node": "a"}]}
            }),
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

/// Returns the stand-in's answer `shop.busy`, which says that another attempt could help: the runners' suite's failure of `refund`, at each attempt of its case `thin_failed`.
#[cfg(test)]
pub(super) fn busy() -> Value {
    let case = crate::case("thin_failed");
    let node = graphs::Name("refund".to_owned());
    crate::answer(case.settlement(&node, NonZeroU32::MIN).unwrap())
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

/// Returns the error `attempt.crashed`, a type of the engine's that a worker's library gives, saying that no other attempt could help.
#[cfg(test)]
pub(super) fn crashed() -> Value {
    json!({"type": "attempt.crashed", "message": "m", "retryable": false})
}

/// Returns the manifest of the effect `shop.refund`, as the runners' suite has it, and where `example` says so with two examples, whose outputs hold the `refund_id` `r0` and then `r9`.
#[cfg(test)]
fn refund(example: Example) -> Value {
    let mut manifest = crate::refund();
    if let (Example::Given, Some(fields)) = (example, manifest.as_object_mut()) {
        fields.insert(
            "examples".to_owned(),
            json!([
                {"with": {"order_id": "o1"}, "port": "main", "output": {"refund_id": "r0"}},
                {"with": {"order_id": "o9"}, "port": "main", "output": {"refund_id": "r9"}}
            ]),
        );
    }
    manifest
}

/// Returns the manifest of the effect `shop.cancel`: `shop.refund`'s as the runners' suite has it ([`crate::refund`]), under another name, with an example whose output holds the `refund_id` `c0`, which `shop.refund`'s port takes too.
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

/// Whether the manifests of `shop.pack` and of `shop.refund` hold examples.
#[derive(Clone, Copy, Debug)]
pub(super) enum Example {
    /// Each holds two, `shop.refund`'s with the `refund_id` `r0` and then `r9`, and the manifest of `shop.cancel`, with an example of its own, stands before them in the lock file and in the revision of a document that names both.
    Given,
    /// Each holds none.
    None,
}

/// Returns a scenario named `a rehearsal` of the document at `returns.json`, with `more`'s members beside its own.
#[cfg(test)]
pub(super) fn scenario(more: &Value) -> Value {
    let mut scenario = json!({"scenario": 1, "name": "a rehearsal", "document": "returns.json"});
    if let (Some(fields), Some(more)) = (scenario.as_object_mut(), more.as_object()) {
        fields.extend(more.clone());
    }
    scenario
}

/// Returns `scenario` read and fitted to `document`, beside a lock file that holds `shop.pack`'s manifest and `shop.refund`'s, with their examples and after `shop.cancel`'s where `example` says so.
#[cfg(test)]
pub(super) fn fitted_to(document: &str, example: Example, scenario: &Value) -> Fitted {
    let kinds = match example {
        Example::Given => json!([cancel(), packing::pack(example), refund(example)]),
        Example::None => json!([packing::pack(example), refund(example)]),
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

/// Returns the record of a rehearsal that stopped as `ended`, `waiting` or `unanswered`, as a value.
#[cfg(test)]
pub(super) fn record_of(rehearsed: &Rehearsed) -> Value {
    match rehearsed {
        Rehearsed::Ended {
            scenario: _,
            arrivals: _,
            record,
            differences: _,
        }
        | Rehearsed::Waiting {
            scenario: _,
            arrivals: _,
            record,
            differences: _,
        }
        | Rehearsed::Unanswered {
            scenario: _,
            node: _,
            arrivals: _,
            record,
            differences: _,
        } => serde_json::to_value(record).unwrap(),
        Rehearsed::Refused {
            scenario: _,
            refusal: _,
            arrivals: _,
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
