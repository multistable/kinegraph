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
//! which would be resolved against the port's whole schema, or `$schema`, since the draft of
//! such a schema is not the schema's to name. Such a schema holds no `x-stated-by` either: that
//! keyword marks a position of a manifest's port. An expression stands where its position takes
//! one, parsed within its bounds (bounds §2), and the judgment of each field gives it by its form.

use std::collections::{BTreeMap, BTreeSet};

use graphs::{ErrorType, Name, StatedFailure};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::attempts;
use crate::findings::{Findings, Object};
use crate::forms::{self, Form, NO_EXPRESSION, form, path_text};
use crate::graph::{Effect, Formed, Shape};
use crate::kinds::Ports;
use crate::lock::Manifest;
use crate::lock::schemas::{self, Takes};

/// Judges a node of an effect, `object` at `at`, whose kind and version are `written`, by the
/// kind's `manifest`, and returns its ports, `main` and `error` (manifest §3), at the node, and
/// its shape, where every field that the shape holds was taken, as [`effect`] says.
pub(crate) fn judge(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    manifest: &Manifest,
    written: &Value,
) -> (Ports, Option<Shape>) {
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
    let configuration = stated
        .get("config")
        .and_then(Value::as_object)
        .and_then(|config| {
            let empty = Value::Object(Map::new());
            match object.get("with") {
                Some(with) => configuration(findings, &at.key("with"), with, config, stated),
                None => configuration(findings, at, &empty, config, stated),
            }
        });
    let ports = [Name::main(), Name::error()]
        .into_iter()
        .map(|port| (port, at.clone()))
        .collect();
    let shape = configuration.and_then(|configuration| effect(object, manifest, configuration));
    (ports, shape)
}

/// Judges `with`, a node's configuration at `at`, by `config`, the schema of an exact object
/// that the kind's manifest, `stated`, gives it: no field that `config` does not declare, each
/// that `config`'s own `required` names, and in each field a form that its position takes.
/// `with` is an empty object where the node writes none, at the node. Returns each field that
/// the node writes by its form: an expression, parsed, where its position takes one, and a
/// literal where it takes none and `x-stated-by` names the field; none where a field is refused.
fn configuration(
    findings: &mut Findings,
    at: &Pointer,
    with: &Value,
    config: &Map<String, Value>,
    stated: &Map<String, Value>,
) -> Option<BTreeMap<String, Formed>> {
    let empty = Map::new();
    let declared = config
        .get("properties")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let fields: Vec<&str> = declared.keys().map(String::as_str).collect();
    let with = findings
        .object(at, with, Object::Configured, &fields)
        .ok()?;
    let required = config.get("required").and_then(Value::as_array);
    for field in required.into_iter().flatten().filter_map(Value::as_str) {
        findings.required(at, with, Object::Configured, field).ok();
    }
    let whole = schemas::takes(config);
    let stated_by = stated_by(stated);
    let fields: Vec<_> = with
        .iter()
        .filter_map(|(field, value)| {
            let takes = taken(declared.get(field)?, whole);
            let at = at.key(field);
            let formed = match (takes, form(value)) {
                (Some(Takes::Template), _) => unchecked(findings, at, "\"template\""),
                (Some(Takes::Secret), _) => unchecked(findings, at, "\"secret\""),
                (Some(Takes::Expression) | None, Form::NoExpression) => {
                    findings.add(at, NO_EXPRESSION.to_owned());
                    None
                }
                (Some(Takes::Expression), Form::Expression) => {
                    let text = value.get("$expr").and_then(Value::as_str)?;
                    forms::expression(findings, &at, text)
                        .ok()
                        .map(Formed::Expression)
                }
                (None, Form::Expression) => {
                    let message = "This position takes no expression, as the kind's manifest \
                                   leaves it without \"x-takes\", and this value is one: write a \
                                   literal.";
                    findings.add(at, message.to_owned());
                    None
                }
                (None, Form::Literal) if stated_by.contains(field.as_str()) => {
                    let schema = findings.schema(&at, value).ok()?;
                    stated_schema(findings, &at, &schema).then(|| Formed::Literal(value.clone()))
                }
                (Some(Takes::Expression), Form::Literal) => {
                    match value.as_str().and_then(path_text) {
                        Some(meant) => {
                            findings.add(at, meant);
                        }
                        None => literal(findings, at),
                    }
                    None
                }
                (None, Form::Literal) => {
                    literal(findings, at);
                    None
                }
            };
            Some(formed.map(|formed| (field.clone(), formed)))
        })
        .collect();
    fields.into_iter().collect()
}

/// Adds a finding at each keyword that `schema`, the schema that a node's field at `at` states
/// for a position of a port, holds at any of its positions and may not hold once it is put in
/// whole at that position of `main`'s schema, where types §2.1 reads it on its own, as
/// [`unstated`] says. A value of `enum`, `const`, `default` or `examples` is no position.
/// Returns whether it holds none.
fn stated_schema(findings: &mut Findings, at: &Pointer, schema: &Map<String, Value>) -> bool {
    let mut holds_none = true;
    schemas::positions(schema, at, &mut |position, at| {
        for keyword in position.keys() {
            if let Some(message) = unstated(keyword) {
                findings.add(at.key(keyword), message);
                holds_none = false;
            }
        }
    });
    holds_none
}

/// Returns the finding of `keyword` at a position of a schema that a node states for a position of
/// a port, where it may not stand: a reference, a base or an anchor, which would be resolved
/// against the port's whole schema; `$schema`, since the draft of such a schema is not the
/// schema's to name; and `x-stated-by`, which marks a position of a manifest's port. None where
/// it may.
fn unstated(keyword: &str) -> Option<String> {
    let quoted = Value::from(keyword);
    match keyword {
        "$ref" | "$dynamicRef" | "$id" | "$anchor" | "$dynamicAnchor" => Some(format!(
            "This build does not check {quoted} in a schema that a node states for a position of \
             a port, since it would be resolved against the port's whole schema."
        )),
        "$schema" => Some(format!(
            "This build does not check {quoted} in a schema that a node states for a position of \
             a port, since the draft of such a schema is not the schema's to name."
        )),
        "x-stated-by" => Some(format!(
            "{quoted} marks a position of a manifest's port that each node states, and this schema \
             is a node's, where it marks none."
        )),
        _ => None,
    }
}

/// Adds the finding, at `at`, of what a position that takes `what`, a template or a secret,
/// holds: this build does not check it. Gives no form, so that it reads as the refusal it is.
fn unchecked(findings: &mut Findings, at: Pointer, what: &str) -> Option<Formed> {
    let message = format!("This build does not check what a position that takes a {what} holds.");
    findings.add(at, message);
    None
}

/// Adds the finding, at `at`, of a literal in a node's configuration, which this build does not
/// check, since it would read the type of its position.
fn literal(findings: &mut Findings, at: Pointer) {
    let message = "This build does not check a literal in a node's configuration, since it would \
                   read the type of its position.";
    findings.add(at, message.to_owned());
}

/// Returns what a field of a node's configuration takes, whose position in `config` is
/// `position`: what the position's own `x-takes` says, else what `config`'s says, `whole`
/// (manifest §2).
fn taken(position: &Value, whole: Option<Takes>) -> Option<Takes> {
    position.as_object().and_then(schemas::takes).or(whole)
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
/// and `timeout_seconds` resolved, the schema of what it emits on `main`, its `configuration` by
/// form, as [`configuration`] judged it, its kind's `config`, and the failures that its kind
/// states.
///
/// None where a value that it reads is not of its form, and only then: the lock file's check
/// refuses such a value in the manifest, and [`judge`] in the node, each with a finding, so a
/// node of no shape always stands beside a finding, and the check never refuses with none.
fn effect(
    object: &Map<String, Value>,
    manifest: &Manifest,
    configuration: BTreeMap<String, Formed>,
) -> Option<Shape> {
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
            Some(value) => match (value, form(value)) {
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
    let config_schema = stated.get("config").and_then(Value::as_object)?;
    Some(Shape::Effect(Effect {
        retry: attempts::resolved(object.get("retry"), stated.get("retry"))?,
        timeout_seconds: attempts::timeout_resolved(
            object.get("timeout_seconds"),
            stated.get("timeout_seconds"),
        )?,
        main_schema,
        configuration,
        config_schema: config_schema.clone(),
        failures: failures(stated.get("failures"))?,
    }))
}

/// Returns the failures that `failures`, a manifest's field as written, states, by error type;
/// none stated where it is left out (errors §4). None where one is not of its form, which the
/// lock file's check refuses.
fn failures(failures: Option<&Value>) -> Option<BTreeMap<ErrorType, StatedFailure>> {
    let Some(failures) = failures else {
        return Some(BTreeMap::new());
    };
    failures
        .as_object()?
        .iter()
        .map(|(error_type, failure)| {
            let description = failure.get("description")?.as_str()?.to_owned();
            let details = match failure.get("details") {
                Some(details) => Some(details.as_object()?.clone()),
                None => None,
            };
            let failure = StatedFailure {
                description,
                details,
            };
            Some((ErrorType(error_type.clone()), failure))
        })
        .collect()
}
