// SPDX-License-Identifier: Apache-2.0
//! The check of a node of an effect, by the manifest that the lock file holds of its kind: its
//! `retry` and `timeout_seconds` (document §2), and its configuration as an exact object of the
//! fields that `config` declares, each holding a form that its position takes (manifest §2,
//! document §4, §7, 1 and 10).
//!
//! Each field is judged by what its position takes, as the table of `takes.rs` says, and each
//! literal part of it is held to `config` at its own position by the validator that the lock
//! file's check read, each keyword that it does not meet a finding in our words. What this build
//! does not check is refused, never tried: a node of a kind whose manifest states
//! `non_retryable_error_types` or `connection`; a node's own `non_retryable_error_types` and
//! `connection`; what a position that takes a template or a secret holds; and, in a schema that
//! a field named by `x-stated-by` holds, a reference, a base, an anchor, which would be resolved
//! against the port's whole schema, or `$schema`, since the draft of such a schema is not the
//! schema's to name. Such a schema holds no `x-stated-by` either: that
//! keyword marks a position of a manifest's port. It is read by the validator, as `config` is,
//! and what the validator does not read in it is refused (manifest §3). An expression stands where its position takes
//! one, parsed within its bounds (bounds §2), and the judgment of each field gives it by its form.

use std::collections::{BTreeMap, BTreeSet};

use graphs::{ErrorType, Name, StatedFailure};
use pointer::Pointer;
use serde_json::{Map, Value};
use validator::{Unmet, Validator};

use crate::attempts;
use crate::findings::{Findings, Object, Refused};
use crate::forms::Form;
use crate::forms::form;
use crate::forms::takes::{self, Because, Position, Takes};
use crate::graph::{Effect, Formed, Shape};
use crate::kinds::Ports;
use crate::lock::Manifest;
use crate::lock::schemas;
use crate::read::{self, Reading, Schema};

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
    let configuration = stated.get("config").and_then(|config| {
        let empty = Value::Object(Map::new());
        let validator = manifest.schemas().config.as_ref().map(Schema::validator);
        match object.get("with") {
            Some(with) => configuration(findings, &at.key("with"), with, config, stated, validator),
            None => configuration(findings, at, &empty, config, stated, validator),
        }
    });
    let ports = [Name::main(), Name::error()]
        .into_iter()
        .map(|port| (port, at.clone()))
        .collect();
    let shape = configuration
        .and_then(|configuration| effect(findings, at, object, manifest, configuration));
    (ports, shape)
}

/// Judges `with`, a node's configuration at `at`, by `config`, the schema of an exact object
/// that the kind's manifest, `stated`, gives it: no field that `config` does not declare, each
/// that `config`'s own `required` names, and in each field a form that its position takes, as
/// the table of `takes.rs` says. `with` is an empty object where the node writes none, at the
/// node. Each literal part of a field is held to `config` at its position, where a schema
/// reaches it, by `validator`, which the lock file's check read. Returns each field that the
/// node writes by its form; none where a field is refused.
fn configuration(
    findings: &mut Findings,
    at: &Pointer,
    with: &Value,
    config: &Value,
    stated: &Map<String, Value>,
    validator: Option<&Validator>,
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
    let root = Position::root(config);
    let whole = root.takes().unwrap_or(Takes::Literal(Because::Manifest));
    let stated_by = stated_by(stated);
    let fields: Vec<_> = with
        .iter()
        .filter(|(field, _)| declared.contains_key(field.as_str()))
        .map(|(field, value)| {
            let at = at.key(field);
            let position = root.member(field);
            let formed = takes::formed(findings, &at, value, whole, Some(&position)).ok()?;
            if stated_by.contains(field.as_str()) {
                let schema = findings.schema(&at, value).ok()?;
                stated_schema(findings, &at, &schema).then_some(())?;
            }
            if let Some(validator) = validator {
                held(findings, &at, &formed, &position, validator);
            }
            Some((field.clone(), formed))
        })
        .collect();
    fields.into_iter().collect()
}

/// Adds a finding at each place in `formed`, a node's field at `at` judged at `position`, where
/// a literal part does not fit `config` at its own position, as `validator` reads it: the whole
/// field where it is a literal, and else each largest literal part inside it where a schema
/// reaches its position. What stands beside such a position is the run's to judge (types §2.5).
fn held(
    findings: &mut Findings,
    at: &Pointer,
    formed: &Formed,
    position: &Position<'_>,
    validator: &Validator,
) {
    match formed {
        Formed::Literal(value) => {
            let Some(validator) = position.held_at().and_then(|at| validator.at(at)) else {
                return;
            };
            for unmet in validator.unmet(value) {
                let (place, message) = unfit(at, value, &unmet, HeldTo::Config);
                findings.add(place, message);
            }
        }
        Formed::Expression(_) => {}
        Formed::Object(members) => {
            for (key, member) in members {
                held(
                    findings,
                    &at.key(key),
                    member,
                    &position.member(key),
                    validator,
                );
            }
        }
        Formed::List(items) => {
            for (index, item) in items.iter().enumerate() {
                held(
                    findings,
                    &at.index(index),
                    item,
                    &position.item(index),
                    validator,
                );
            }
        }
    }
}

/// The schema that a literal is held to, which the finding of a keyword that it does not meet
/// names.
#[derive(Debug, Clone, Copy)]
pub(crate) enum HeldTo<'s> {
    /// The kind's `config`.
    Config,
    /// The schema of the kind's port of this name.
    Port(&'s str),
}

impl HeldTo<'_> {
    /// Returns the schema's name, after "the".
    fn named(self) -> String {
        match self {
            Self::Config => "kind's \"config\"".to_owned(),
            Self::Port(port) => format!("schema of {}", Value::from(port)),
        }
    }
}

/// Returns the finding of `unmet`, a keyword that `value`, a literal at `at`, does not meet:
/// where it stands, and what the schema that it is `held_to` takes there and what stands
/// there, in our words: the one sentence of such a keyword, of a node's configuration and of an
/// example alike. A key that is not there is found at the object that does not hold it, and so
/// is a key that does not fit, which the validator says of the object's keys.
pub(crate) fn unfit(
    at: &Pointer,
    value: &Value,
    unmet: &Unmet,
    held_to: HeldTo<'_>,
) -> (Pointer, String) {
    let mut steps: Vec<String> = unmet.at.steps().collect();
    let expectation = unmet.expectation();
    let schema = held_to.named();
    let message = match value.pointer(unmet.at.as_str()) {
        None => {
            let key = Value::from(steps.pop().unwrap_or_default());
            format!("This object does not hold {key}, and the {schema} takes {expectation} here.")
        }
        Some(_) if unmet.of_a_key => format!(
            "The {schema} takes {expectation} here, and this object holds a key that does not \
             fit."
        ),
        Some(found) => {
            let found = kind(found);
            format!("The {schema} takes {expectation} here, and this value is {found}.")
        }
    };
    let place = steps.iter().fold(at.clone(), |place, step| place.key(step));
    (place, message)
}

/// Returns the kind of `value`, in our words.
fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

/// Adds a finding at each keyword that `schema`, the schema that a node's field at `at` states
/// for a position of a port, or an example's field, holds at any of its positions and may not
/// hold once it is put in whole at that position of `main`'s schema, where types §2.1 reads it
/// on its own, as [`unstated`] says; and, where it holds none, the findings of what the
/// validator does not read in it, as `read.rs` reads a schema (manifest §3): one judge of
/// both. A value of `enum`, `const`, `default` or `examples` is no position. Returns whether it
/// is refused for neither.
pub(crate) fn stated_schema(
    findings: &mut Findings,
    at: &Pointer,
    schema: &Map<String, Value>,
) -> bool {
    let mut holds_none = true;
    schemas::positions(schema, at, &mut |position, at| {
        for keyword in position.keys() {
            if let Some(message) = unstated(keyword) {
                findings.add(at.key(keyword), message);
                holds_none = false;
            }
        }
    });
    holds_none && read::schema(findings, at, schema, Reading::Stated).is_ok()
}

/// Returns `main`, the schema of a manifest's port `main` with its validator, with each
/// position that `x-stated-by` leaves to a node taking the schema that `stated` gives its
/// field, or `{}`, the schema of `unknown`, where it gives none (manifest §3, types §2.1):
/// `main` itself where it leaves no position to a node; else the two read as one, once, both of
/// 2020-12, the one draft of a port's schema that leaves a position to a node. A node's effect
/// and an example are held by this one road. Refused, with a finding at `at`, the configuration
/// that states them, where the validator does not read them as one.
pub(crate) fn stated_main(
    findings: &mut Findings,
    at: &Pointer,
    main: &Schema,
    stated: &BTreeMap<String, Map<String, Value>>,
) -> Result<Schema, Refused> {
    let mut marked = false;
    let schema = schemas::replaced(main.written(), &mut |position| {
        let field = position.get("x-stated-by")?.as_str()?;
        marked = true;
        Some(stated.get(field).cloned().unwrap_or_default())
    });
    if !marked {
        return Ok(main.clone());
    }
    // No input reaches a refusal here. `main` was read whole, each position that it leaves to a
    // node holding `x-stated-by` alone, and each stated schema alone, with no reference, base,
    // anchor or `$schema`; so a reference in `main` resolves outside every such position, or at
    // one, which a stated schema replaces whole, and the two are read as one wherever each was.
    read::schema(findings, at, &schema, Reading::Composed)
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

/// Returns the fields of `config` that `x-stated-by` names in the schema of the manifest's
/// port `main`, each of which holds a schema on a node (manifest §3).
pub(crate) fn stated_by(stated: &Map<String, Value>) -> BTreeSet<String> {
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
/// node of no shape always stands beside a finding, and the check never refuses with none. A
/// manifest in a lock file that was taken has each of its schemas read, and a node whose field
/// is refused, a stated schema among them, has no configuration to give one.
fn effect(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    manifest: &Manifest,
    configuration: BTreeMap<String, Formed>,
) -> Option<Shape> {
    let stated = manifest.written();
    let read = manifest.schemas();
    let with = object.get("with").and_then(Value::as_object);
    let with_at = with.map_or_else(|| at.clone(), |_| at.key("with"));
    let mut given = BTreeMap::new();
    for field in stated_by(stated) {
        let Some(value) = with.and_then(|with| with.get(&field)) else {
            continue;
        };
        match (value, form(value)) {
            (Value::Object(schema), Form::Literal) => {
                given.insert(field, schema.clone());
            }
            (_, Form::Literal | Form::Expression | Form::NoExpression) => return None,
        }
    }
    let main_schema = stated_main(findings, &with_at, read.main.as_ref()?, &given).ok()?;
    Some(Shape::Effect(Effect {
        retry: attempts::resolved(object.get("retry"), stated.get("retry"))?,
        timeout_seconds: attempts::timeout_resolved(
            object.get("timeout_seconds"),
            stated.get("timeout_seconds"),
        )?,
        main_schema,
        configuration,
        config_schema: read.config.clone()?,
        failures: failures(stated.get("failures"))?,
        details: read.details.clone(),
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
