// SPDX-License-Identifier: Apache-2.0
//! The check of a node of an effect, by the manifest that the lock file holds of its kind: its
//! `retry` and `timeout_seconds` (document §2), and its configuration as an exact object of the
//! fields that `config` declares, each holding a form that its position takes (manifest §2,
//! document §4, §7, 1 and 10).
//!
//! What this build does not check is refused, never tried: a node of a kind whose manifest states
//! `non_retryable_error_types` or `connection`; a node's own `non_retryable_error_types` and
//! `connection`; what a position that takes a template or a secret holds; a literal at any position
//! but one that `x-stated-by` names, since the check would read the position's type to judge it;
//! and, in a schema that a field named by `x-stated-by` holds, a reference, a base, an anchor,
//! which would be resolved against the port's whole schema, or `$schema`, since, put in at its
//! position, the schema is read as 2020-12 whatever draft it names. Such a schema holds no
//! `x-stated-by` either: that keyword marks a position of a manifest's port. An expression stands
//! where its position takes one, and its text is kept as written.

use std::collections::BTreeSet;

use graphs::Name;
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::attempts;
use crate::findings::{Findings, Form, NO_EXPRESSION, Object, expression};
use crate::graph::{Effect, Shape};
use crate::kinds::Ports;
use crate::lock::Manifest;
use crate::lock::schemas::{self, Takes};

/// Judges a node of an effect, `object` at `at`, whose kind and version are `written`, by the
/// kind's `manifest`, and returns its ports: `main` and `error` (manifest §3), at the node.
pub(crate) fn judge(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    manifest: &Manifest,
    written: &Value,
) -> Ports {
    let stated = manifest.written();
    let retry = stated.get("retry").and_then(Value::as_object);
    let listed = retry.is_some_and(|retry| retry.contains_key("non_retryable_error_types"));
    for (field, states) in [
        ("non_retryable_error_types", listed),
        ("connection", stated.contains_key("connection")),
    ] {
        if states {
            let quoted = Value::from(field);
            let message = format!(
                "This build does not check {quoted}, which the manifest of {written} states."
            );
            findings.add(at.key("kind"), message);
        }
    }
    if let Some(retry) = object.get("retry") {
        let at = at.key("retry");
        let retry = attempts::retry(findings, &at, retry);
        if retry.is_some_and(|retry| retry.contains_key("non_retryable_error_types")) {
            let message = "This build does not check \"non_retryable_error_types\".";
            findings.add(at.key("non_retryable_error_types"), message.to_owned());
        }
    }
    if let Some(timeout) = object.get("timeout_seconds") {
        attempts::timeout(findings, &at.key("timeout_seconds"), timeout);
    }
    if object.contains_key("connection") {
        let message = "This build does not check \"connection\".";
        findings.add(at.key("connection"), message.to_owned());
    }
    if let Some(config) = stated.get("config").and_then(Value::as_object) {
        let empty = Value::Object(Map::new());
        match object.get("with") {
            Some(with) => configuration(findings, &at.key("with"), with, config, stated),
            None => configuration(findings, at, &empty, config, stated),
        }
    }
    ["main", "error"]
        .into_iter()
        .map(|port| (Name(port.to_owned()), at.clone()))
        .collect()
}

/// Judges `with`, a node's configuration at `at`, by `config`, the schema of an exact object
/// that the kind's manifest, `stated`, gives it: no field that `config` does not declare, each
/// that it requires, and in each field a form that its position takes. `with` is an empty
/// object where the node writes none, at the node.
fn configuration(
    findings: &mut Findings,
    at: &Pointer,
    with: &Value,
    config: &Map<String, Value>,
    stated: &Map<String, Value>,
) {
    let empty = Map::new();
    let declared = config
        .get("properties")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let fields: Vec<&str> = declared.keys().map(String::as_str).collect();
    let Some(with) = findings.object(at, with, Object::Configured, &fields) else {
        return;
    };
    let required = config.get("required").and_then(Value::as_array);
    for field in required.into_iter().flatten().filter_map(Value::as_str) {
        findings.required(at, with, Object::Configured, field);
    }
    let whole = schemas::takes(config);
    let stated_by = stated_by(stated);
    for (field, value) in with {
        let Some(position) = declared.get(field) else {
            continue;
        };
        let takes = position.as_object().and_then(schemas::takes).or(whole);
        let at = at.key(field);
        match (takes, expression(value)) {
            (Some(Takes::Template), _) => unchecked(findings, at, "\"template\""),
            (Some(Takes::Secret), _) => unchecked(findings, at, "\"secret\""),
            (Some(Takes::Expression) | None, Form::NoExpression) => {
                findings.add(at, NO_EXPRESSION.to_owned());
            }
            (Some(Takes::Expression), Form::Expression) => {}
            (None, Form::Expression) => {
                let message = "This position takes no expression, as the kind's manifest leaves \
                               it without \"x-takes\", and this value is one: write a literal.";
                findings.add(at, message.to_owned());
            }
            (None, Form::Literal) if stated_by.contains(field.as_str()) => {
                if let Some(schema) = findings.schema(&at, value) {
                    stated_schema(findings, &at, &schema);
                }
            }
            (Some(Takes::Expression) | None, Form::Literal) => literal(findings, at),
        }
    }
}

/// Adds a finding at each keyword that `schema`, the schema that a node's field at `at` states
/// for a position of a port, holds at any of its positions and may not hold once it is put in
/// whole at that position of `main`'s schema, where types §2.1 reads it on its own, as
/// [`unstated`] says. A value of `enum`, `const`, `default` or `examples` is no position.
fn stated_schema(findings: &mut Findings, at: &Pointer, schema: &Map<String, Value>) {
    schemas::positions(schema, at, &mut |position, at| {
        for keyword in position.keys() {
            if let Some(message) = unstated(keyword) {
                findings.add(at.key(keyword), message);
            }
        }
    });
}

/// Returns the finding of `keyword` at a position of a schema that a node states for a position of
/// a port, where it may not stand: a reference, a base or an anchor, which would be resolved
/// against the port's whole schema; `$schema`, since, put in at its position, the schema is read as
/// 2020-12 whatever draft it names; and `x-stated-by`, which marks a position of a manifest's port.
/// None where it may.
fn unstated(keyword: &str) -> Option<String> {
    let quoted = Value::from(keyword);
    match keyword {
        "$ref" | "$dynamicRef" | "$id" | "$anchor" | "$dynamicAnchor" => Some(format!(
            "This build does not check {quoted} in a schema that a node states for a position of \
             a port, since it would be resolved against the port's whole schema."
        )),
        "$schema" => Some(format!(
            "This build does not check {quoted} in a schema that a node states for a position of \
             a port, since, put in at its position, the schema is read as 2020-12 whatever draft \
             it names."
        )),
        "x-stated-by" => Some(format!(
            "{quoted} marks a position of a manifest's port that each node states, and this schema \
             is a node's, where it marks none."
        )),
        _ => None,
    }
}

/// Adds the finding, at `at`, of what a position that takes `what`, a template or a secret,
/// holds: this build does not check it.
fn unchecked(findings: &mut Findings, at: Pointer, what: &str) {
    let message = format!("This build does not check what a position that takes a {what} holds.");
    findings.add(at, message);
}

/// Adds the finding, at `at`, of a literal in a node's configuration, which this build does not
/// check, since it would read the type of its position.
fn literal(findings: &mut Findings, at: Pointer) {
    let message = "This build does not check a literal in a node's configuration, since it would \
                   read the type of its position.";
    findings.add(at, message.to_owned());
}

/// Returns the fields of `config` that `x-stated-by` names in the schema of the manifest's
/// port `main`, each of which holds a schema on a node (manifest §3).
fn stated_by(stated: &Map<String, Value>) -> BTreeSet<String> {
    let mut named = BTreeSet::new();
    let schema = stated
        .get("ports")
        .and_then(|ports| ports.get("main"))
        .and_then(|main| main.get("schema"))
        .and_then(Value::as_object);
    if let Some(schema) = schema {
        schemas::positions(schema, &Pointer::root(), &mut |position, _| {
            if let Some(field) = position.get("x-stated-by").and_then(Value::as_str) {
                named.insert(field.to_owned());
            }
        });
    }
    named
}

/// Returns the shape of a node of an effect, `object`, by its kind's `manifest`: its `retry`
/// and `timeout_seconds` resolved, the schema of what it emits on `main`, and its configuration
/// as written.
///
/// None where a value that it reads is not of its form, and only then: the lock file's check
/// refuses such a value in the manifest, and [`judge`] in the node, each with a finding, so a
/// node of no shape always stands beside a finding, and the check never refuses with none.
pub(crate) fn effect(object: &Map<String, Value>, manifest: &Manifest) -> Option<Shape> {
    let stated = manifest.written();
    let schema = stated
        .get("ports")
        .and_then(|ports| ports.get("main"))
        .and_then(|main| main.get("schema"))
        .and_then(Value::as_object)?;
    let with = object.get("with").and_then(Value::as_object);
    let mut formed = true;
    let main_schema = schemas::replaced(schema, &mut |position| {
        let field = position.get("x-stated-by")?.as_str()?;
        match with.and_then(|with| with.get(field)) {
            None => Some(Map::new()),
            Some(value) => match (value, expression(value)) {
                (Value::Object(schema), Form::Literal) => Some(schema.clone()),
                (_, Form::Literal | Form::Expression | Form::NoExpression) => {
                    formed = false;
                    Some(Map::new())
                }
            },
        }
    });
    if !formed {
        return None;
    }
    Some(Shape::Effect(Effect {
        retry: attempts::resolved(object.get("retry"), stated.get("retry"))?,
        timeout_seconds: attempts::timeout_resolved(
            object.get("timeout_seconds"),
            stated.get("timeout_seconds"),
        )?,
        main_schema,
        with: with.cloned(),
    }))
}
