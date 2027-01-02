// SPDX-License-Identifier: Apache-2.0
//! The checks of a document: what its graph shows, the forms of its fields, its kinds, its
//! structure, what each of four kinds takes, a node of an effect by its manifest, a schema that a node
//! states for a position of `main`, the order of its findings, and what it names before it is
//! checked; and what they share: a document of those four kinds, a start, a transform, a switch and a
//! wait, changed in one place, and what the check makes of it beside a lock file.

mod configurations;
mod configured;
mod effects;
mod expressions;
mod fields;
mod forms;
mod graph;
mod guards;
mod kinds;
mod literals;
mod named;
mod places;
mod stated;
mod structure;
mod unread;
mod work;

use graphs::{Name, Rule};
use jsonata::{Path, Step};
use kinegraph_check::{Effect, Formed, Graph, Guard, LockFile, Shape, check, parse};
use serde_json::{Value, json};
use template::Part;
use validator::Validator;

/// Returns a document of four kinds: a start, a transform, a switch of two ports, a wait on
/// one of them, and a transform that both reach.
pub(crate) fn document() -> Value {
    json!({
        "kinegraph": 1,
        "name": "refunds",
        "input_schema": {"type": "object"},
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "amount", "kind": "transform@1", "with": {"value": {"$expr": "input.cents"}}},
            {"id": "route", "kind": "switch@1", "with": {
                "cases": [{"port": "large", "when": {"$expr": "steps.amount.output.value > 100"}}],
                "default_port": "small"
            }},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 86400}},
            {"id": "done", "kind": "transform@1", "join": "any_success", "with": {"value": true}}
        ],
        "edges": [
            {"from": "start", "to": "amount"},
            {"from": "amount", "to": "route"},
            {"from": "route", "port": "large", "to": "hold"},
            {"from": "route", "port": "small", "to": "done"},
            {"from": "hold", "to": "done"}
        ],
        "output": {"done": {"$expr": "steps.done.output.value"}}
    })
}

/// Returns `document` with `value` at `at`, a pointer whose last step is a key of an object or
/// an index of a list, one past its last item to add one; with nothing there where `value` is
/// none.
pub(crate) fn changed(mut document: Value, at: &str, value: Option<Value>) -> Value {
    let (parent, last) = at.rsplit_once('/').unwrap();
    match (document.pointer_mut(parent).unwrap(), value) {
        (Value::Object(object), Some(value)) => {
            object.insert(last.to_owned(), value);
        }
        (Value::Object(object), None) => {
            object.shift_remove(last).unwrap();
        }
        (Value::Array(items), Some(value)) if last.parse::<usize>().unwrap() == items.len() => {
            items.push(value);
        }
        (Value::Array(items), Some(value)) => items[last.parse::<usize>().unwrap()] = value,
        (Value::Array(items), None) => {
            items.remove(last.parse().unwrap());
        }
        (_, _) => panic!("{at} is in no object and no list"),
    }
    document
}

/// Returns the graph that the check makes of `document`, written out and parsed, beside the
/// lock file of a project of no kinds of its own, or its findings, each as its `at`, its rule and its
/// message.
pub(crate) fn checked(document: &Value) -> Result<Graph, Vec<Found>> {
    checked_beside(document, &LockFile::empty())
}

/// Returns the graph that the check makes of `document`, written out and parsed, beside
/// `lock_file`, or its findings, each as its `at`, its rule and its message.
pub(crate) fn checked_beside(document: &Value, lock_file: &LockFile) -> Result<Graph, Vec<Found>> {
    let parsed = parse(&document.to_string(), None).unwrap();
    check(&parsed, lock_file).map_err(|findings| {
        findings
            .into_iter()
            .map(|finding| (finding.at.to_string(), finding.rule, finding.message))
            .collect()
    })
}

/// Returns the graph of a start and a node of `shop.ping@1`, whose node states `node` beside
/// its kind and whose manifest states `manifest` beside its own fields, each an object of fields
/// to add; or its findings.
pub(crate) fn pinged(node: &Value, manifest: &Value) -> Result<Graph, Vec<Found>> {
    let mut ping = json!({"id": "ping", "kind": "shop.ping@1"});
    ping.as_object_mut()
        .unwrap()
        .extend(node.as_object().unwrap().clone());
    let mut stated = json!({
        "manifest": 1,
        "kind": "shop.ping",
        "version": "1",
        "shape": "effect",
        "description": "Ping a desk.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object", "required": ["pong"]}}}
    });
    stated
        .as_object_mut()
        .unwrap()
        .extend(manifest.as_object().unwrap().clone());
    let document = json!({
        "kinegraph": 1,
        "name": "pings",
        "nodes": [{"id": "start", "kind": "on_start@1"}, ping],
        "edges": [{"from": "start", "to": "ping"}]
    });
    let lock_file = json!({"lock": 1, "kinds": [stated]});
    let lock_file: LockFile = crate::lock::checked(&lock_file).unwrap();
    checked_beside(&document, &lock_file)
}

/// Returns the effect of the node of `id` in `graph`.
pub(crate) fn effect<'g>(graph: &'g Graph, id: &str) -> &'g Effect {
    let Shape::Effect(effect) = graph.node(&Name(id.to_owned())).unwrap().shape() else {
        panic!("{id} is no effect");
    };
    effect
}

/// Returns the findings that refuse `document`.
pub(crate) fn refused(document: &Value) -> Vec<Found> {
    checked(document).unwrap_err()
}

/// Returns the findings that refuse the [`document`] with `value` at `at`, or with nothing
/// there where `value` is none.
pub(crate) fn refused_with(at: &str, value: Option<Value>) -> Vec<Found> {
    refused(&changed(document(), at, value))
}

/// The finding of an object with the key `$expr` that is no expression, where an expression is
/// asked for.
pub(crate) const NO_EXPRESSION: &str = "An expression is an object with the one key \"$expr\", \
                                        whose value is text, and this object, which holds \
                                        \"$expr\", is not one.";

/// Returns `formed` by its form at each position that has one: `{"literal": value}`,
/// `{"expression": text}`, `{"template": [part, ...]}`, each part a text or `{"slot": path}` by
/// its [`steps`], `{"object": [[key, form], ...]}` by key, or `{"list": [form, ...]}`.
pub(crate) fn form(formed: &Formed) -> Value {
    match formed {
        Formed::Literal(value) => json!({"literal": value}),
        Formed::Expression(expression) => json!({"expression": expression.text()}),
        Formed::Template(template) => {
            let parts: Vec<Value> = (template.parts().iter())
                .map(|part| match part {
                    Part::Text(text) => json!(text),
                    Part::Slot(path) => json!({"slot": steps(path)}),
                })
                .collect();
            json!({"template": parts})
        }
        Formed::Object(members) => {
            let members: Vec<Value> = members
                .iter()
                .map(|(key, member)| json!([key, form(member)]))
                .collect();
            json!({"object": members})
        }
        Formed::List(items) => json!({"list": items.iter().map(form).collect::<Vec<_>>()}),
    }
}

/// Returns `path` by its steps, keys and `[index]`es joined by dots.
pub(crate) fn steps(path: &Path) -> String {
    let steps: Vec<String> = (path.steps().iter())
        .map(|step| match step {
            Step::Key(key) => key.clone(),
            Step::Index(index) => format!("[{index}]"),
        })
        .collect();
    steps.join(".")
}

/// Returns `guard` by its form: `{"expression": text}`, or `{"predicate": subjects}`, the paths
/// that the predicate tests, each by its [`steps`], in the order written.
pub(crate) fn guarded(guard: &Guard) -> Value {
    match guard {
        Guard::Expression(expression) => json!({"expression": expression.text()}),
        Guard::Predicate(predicate) => {
            let subjects: Vec<String> = predicate.subjects().into_iter().map(steps).collect();
            json!({"predicate": subjects})
        }
    }
}

/// A finding as the tests compare it: where it is, its rule and its sentence.
pub(crate) type Found = (String, Rule, String);

/// Returns a finding at `at` of `rule` with `message`, as [`refused`] gives one.
pub(crate) fn found(at: &str, rule: Rule, message: &str) -> Found {
    (at.to_owned(), rule, message.to_owned())
}

/// Returns what `validator` finds unmet in `value`: for each unmet keyword, where it stands in
/// the value, its name, where it stands in the schema, and what it expected.
fn judged(validator: &Validator, value: &Value) -> Vec<(String, String, String, Option<Value>)> {
    (validator.unmet(value).into_iter())
        .map(|unmet| {
            let at = unmet.at.as_str().to_owned();
            let keyword_at = unmet.keyword_at.as_str().to_owned();
            (at, unmet.keyword, keyword_at, unmet.expected)
        })
        .collect()
}

/// Asserts that `whole`, at the subschema that `at` points to, judges each of `values` as
/// `schema`, read alone, judges it, each unmet keyword standing under `at` in the whole: what
/// a reader of the check can know of the schema that the validator was made from. Among
/// `values`, one at least is taken and one at least refused, so that a validator that takes
/// every value is caught.
pub(crate) fn judges_as(whole: &Validator, at: &str, schema: &Value, values: &[Value]) {
    let within = (whole.at(&at.parse().unwrap())).unwrap_or_else(|| panic!("no subschema at {at}"));
    let own = Validator::new(schema).unwrap();
    let outcomes: Vec<_> = (values.iter()).map(|value| judged(&own, value)).collect();
    let taken = outcomes.iter().any(Vec::is_empty);
    let refused = outcomes.iter().any(|unmet| !unmet.is_empty());
    assert!(
        taken && refused,
        "{schema} takes one of {values:?} and refuses one"
    );
    for (value, outcome) in values.iter().zip(outcomes) {
        let placed: Vec<_> = (outcome.into_iter())
            .map(|(place, keyword, keyword_at, expected)| {
                (place, keyword, format!("{at}{keyword_at}"), expected)
            })
            .collect();
        assert_eq!(judged(&within, value), placed, "{value} at {at}");
    }
}
