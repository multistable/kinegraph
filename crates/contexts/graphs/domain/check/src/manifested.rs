// SPDX-License-Identifier: Apache-2.0
//! The check of a node of an effect or of a mounted process, by the manifest that the lock file
//! holds of its kind: its ports (manifest §3), its `retry`, which a mounted process's takes none
//! of, and `timeout_seconds` (document §2), and its configuration as an exact object of the fields
//! that `config` declares, each holding a form that its position takes (manifest §2, document §4,
//! §7, 1 and 10).
//!
//! Each field is judged by what its position takes, as the table of `takes.rs` says, and each
//! literal part of it is held to `config` at its own position by the validator that the lock
//! file's check read, each keyword that it does not meet a finding in our words. What this build
//! does not check is refused, never tried: a node of a kind whose manifest states
//! `non_retryable_error_types` or `connection`; a node's own `non_retryable_error_types` and
//! `connection`; and, in a schema that
//! a field named by `x-stated-by` holds, a reference, a base, an anchor, which would be resolved
//! against the port's whole schema, or `$schema`, since the draft of such a schema is not the
//! schema's to name. Such a schema holds no `x-stated-by` either: that
//! keyword marks a position of a manifest's port. It is read by the validator, as `config` is,
//! and what the validator does not read in it is refused (manifest §3). A position that takes a
//! secret holds the read of one alone, as `forms/reads.rs` says. An expression or a template stands
//! where its position takes one, parsed within its bounds (bounds §2), and the judgment of each
//! field gives it by its form.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use graphs::{ErrorType, Name, Rule};
use pointer::Pointer;
use serde_json::{Map, Value};
use validator::{Unmet, Validator};

use crate::attempts::{self, positive};
use crate::findings::{Findings, Object, Refused};
use crate::forms::Form;
use crate::forms::form;
use crate::forms::takes::{self, Because, Position, Takes};
use crate::graph::{Effect, Failure, Formed, Manifested, Mounted, Port, Shape};
use crate::kinds::Judged;
use crate::lock::{Manifest, closes, schemas};
use crate::read::{self, Reading, Schema};

/// Judges a node of an effect, `object` at `at`, whose kind and version are `written`, by the
/// kind's `manifest`, and returns its ports, `main` and `error` (manifest §3), at the node, and
/// its shape, where every field that the shape holds was taken, as [`manifested`] says.
pub(crate) fn effect(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    manifest: &Manifest,
    written: &Value,
) -> Judged {
    if let Some(retry) = object.get("retry") {
        let at = at.key("retry");
        let retry = attempts::retry(findings, &at, retry);
        if retry.is_some_and(|retry| retry.contains_key("non_retryable_error_types")) {
            let message = "This build does not check \"non_retryable_error_types\".";
            let place = at.key("non_retryable_error_types");
            findings.add(place, Rule::NotChecked, message.to_owned());
        }
    }
    let ports = [Name::main(), Name::error()];
    let read = judge(findings, at, object, manifest, written);
    let shape = read.and_then(|(manifested, mut schemas)| {
        Some(Shape::Effect(Effect {
            retry: attempts::resolved(object.get("retry"), manifest.written().get("retry"))?,
            main_schema: schemas.remove(&Name::main())?,
            manifested,
        }))
    });
    Judged {
        ports: Some(ports.map(|port| (port, at.clone())).into()),
        shape,
    }
}

/// Judges a node of a mounted process, `object` at `at`, whose kind and version are `written`, by
/// the kind's `manifest`, and returns its ports, at the node, and its shape, as [`effect`] does:
/// the ports that the manifest states, by name, and then `failed`, which its shape gives it
/// (manifest §3, foundations §2.3). It takes no `retry`, since its work is tried once (document §2,
/// §7, 9).
pub(crate) fn mounted(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    manifest: &Manifest,
    written: &Value,
) -> Judged {
    if object.contains_key("retry") {
        let message =
            format!("A node of {written} takes no \"retry\", since its kind's work is tried once.");
        findings.add(at.key("retry"), Rule::FieldNotTaken, message);
    }
    let read = manifest.schemas();
    let ports = (read.ports.keys().cloned()).chain([Name("failed".to_owned())]);
    let ports = ports.map(|port| (port, at.clone())).collect();
    let judged = judge(findings, at, object, manifest, written);
    let shape = judged.and_then(|(manifested, schemas)| {
        let ports = (schemas.into_iter())
            .map(|(name, schema)| {
                let stated = manifest.port(&name)?;
                let cap = stated.get("cap").map_or(Some(NonZeroU32::MIN), positive)?;
                let closes = closes(stated);
                Some((
                    name,
                    Port {
                        closes,
                        cap,
                        schema,
                    },
                ))
            })
            .collect::<Option<_>>()?;
        Some(Shape::Mounted(Mounted {
            ports,
            messages: read.messages.clone(),
            manifested,
        }))
    });
    Judged {
        ports: Some(ports),
        shape,
    }
}

/// Judges what a node, `object` at `at`, writes that is judged alike whatever the shape that its
/// kind's `manifest` states: its `timeout_seconds`, its `connection` and its configuration, and
/// what this build does not check of the manifest. `written` is the kind and its version. Returns
/// what [`manifested`] does, where the configuration was taken.
fn judge(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    manifest: &Manifest,
    written: &Value,
) -> Option<(Manifested, BTreeMap<Name, Schema>)> {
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
            findings.add(at.key("kind"), Rule::NotChecked, message);
        }
    }
    if let Some(timeout) = object.get("timeout_seconds") {
        attempts::timeout(findings, &at.key("timeout_seconds"), timeout);
    }
    if object.contains_key("connection") {
        let message = "This build does not check \"connection\".";
        findings.add(at.key("connection"), Rule::NotChecked, message.to_owned());
    }
    let config = stated.get("config")?;
    let empty = Value::Object(Map::new());
    let validator = manifest.schemas().config.as_ref().map(Schema::validator);
    let configuration = match object.get("with") {
        Some(with) => configuration(findings, &at.key("with"), with, config, manifest, validator),
        None => configuration(findings, at, &empty, config, manifest, validator),
    }?;
    manifested(findings, at, object, manifest, configuration)
}

/// Judges `with`, a node's configuration at `at`, by `config`, the schema of an exact object
/// that the kind's `manifest` gives it: no field that `config` does not declare, each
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
    manifest: &Manifest,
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
    let stated_by = &manifest.schemas().stated_by;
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
/// reaches its position. What an expression or a template gives is the run's to judge, and so is
/// what stands beside such a position (types §2.5).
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
                let (place, message) = unfit(at, &unmet, HeldTo::Config);
                findings.add(place, Rule::DoesNotPass, message);
            }
        }
        Formed::Expression(_) | Formed::Template(_) => {}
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

/// Returns the finding of `unmet`, a keyword that a literal at `at` does not meet: where it
/// stands, and what the schema that it is `held_to` takes there and what stands there, in the
/// validator's words: the one sentence of such a keyword, of a node's configuration and of an
/// example alike. A key that is not there is found at the object that does not hold it, and so
/// is a key that does not fit, which the validator says of the object's keys.
pub(crate) fn unfit(at: &Pointer, unmet: &Unmet, held_to: HeldTo<'_>) -> (Pointer, String) {
    let mut steps: Vec<String> = unmet.at.steps().collect();
    let expectation = unmet.expectation();
    let schema = held_to.named();
    let message = match unmet.found_in_words() {
        None => {
            let key = Value::from(steps.pop().unwrap_or_default());
            format!("This object does not hold {key}, and the {schema} takes {expectation} here.")
        }
        Some(_) if unmet.of_a_key => format!(
            "The {schema} takes {expectation} here, and this object holds a key that does not \
             fit."
        ),
        Some(found) => format!("The {schema} takes {expectation} here, and this value is {found}."),
    };
    let place = steps.iter().fold(at.clone(), |place, step| place.key(step));
    (place, message)
}

/// Adds a finding at each keyword that `schema`, the schema that a node's field at `at` states
/// for a position of a port, or an example's field, holds at any of its positions and may not
/// hold once it is put in whole at that position of the port's schema, where types §2.1 reads it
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
            if let Some((rule, message)) = unstated(keyword) {
                findings.add(at.key(keyword), rule, message);
                holds_none = false;
            }
        }
    });
    holds_none && read::schema(findings, at, schema, Reading::Stated).is_ok()
}

/// Returns `schema`, that of the port `port` of a manifest with its validator, with each
/// position that `x-stated-by` leaves to a node taking the schema that `stated` gives its
/// field, or `{}`, the schema of `unknown`, where it gives none (manifest §3, types §2.1): the
/// port's own where it leaves no position to a node; else the two read as one, once, both of
/// 2020-12, the one draft of a port's schema that leaves a position to a node. A node's shape
/// and an example are held by this one road. Refused, with a finding at `at`, the configuration
/// that states them, where the validator does not read them as one.
pub(crate) fn stated_port(
    findings: &mut Findings,
    at: &Pointer,
    (port, schema): (&Name, &Schema),
    stated: &BTreeMap<String, Map<String, Value>>,
) -> Result<Schema, Refused> {
    let mut marked = false;
    let composed = schemas::replaced(schema.written(), &mut |position| {
        let field = position.get("x-stated-by")?.as_str()?;
        marked = true;
        Some(stated.get(field).cloned().unwrap_or_default())
    });
    if !marked {
        return Ok(schema.clone());
    }
    // No input reaches a refusal here. The port's schema was read whole, each position that it
    // leaves to a node holding `x-stated-by` alone, and each stated schema alone, with no
    // reference, base, anchor or `$schema`; so a reference in the port's schema resolves outside
    // every such position, or at one, which a stated schema replaces whole, and the two are read
    // as one wherever each was.
    read::schema(findings, at, &composed, Reading::Composed(&port.0))
}

/// Returns the finding of `keyword` at a position of a schema that a node states for a position of
/// a port, where it may not stand: a reference, a base or an anchor, which would be resolved
/// against the port's whole schema; `$schema`, since the draft of such a schema is not the
/// schema's to name; and `x-stated-by`, which marks a position of a manifest's port. None where
/// it may. Its rule is that this build does not check the keyword, or, of `x-stated-by`, that the
/// schema does not take it.
fn unstated(keyword: &str) -> Option<(Rule, String)> {
    let quoted = Value::from(keyword);
    match keyword {
        "$ref" | "$dynamicRef" | "$id" | "$anchor" | "$dynamicAnchor" => Some((
            Rule::NotChecked,
            format!(
                "This build does not check {quoted} in a schema that a node states for a position \
                 of a port, since it would be resolved against the port's whole schema."
            ),
        )),
        "$schema" => Some((
            Rule::NotChecked,
            format!(
                "This build does not check {quoted} in a schema that a node states for a position \
                 of a port, since the draft of such a schema is not the schema's to name."
            ),
        )),
        "x-stated-by" => Some((
            Rule::FieldNotTaken,
            format!(
                "{quoted} marks a position of a manifest's port that each node states, and this \
                 schema is a node's, where it marks none."
            ),
        )),
        _ => None,
    }
}

/// Returns what the shape of a node, `object` at `at`, holds by its kind's `manifest`, whatever that
/// shape: its `timeout_seconds` resolved, its `configuration` by form, as [`configuration`] judged
/// it, its kind's `config`, and the failures that its kind states; and, by its name, the schema of
/// what the node emits on each port that the manifest states.
///
/// None where a value that it reads is not of its form, and only then: the lock file's check
/// refuses such a value in the manifest, and [`judge`] in the node, each with a finding, so a
/// node of no shape always stands beside a finding, and the check never refuses with none. A
/// manifest in a lock file that was taken has each of its schemas read, and a node whose field
/// is refused, a stated schema among them, has no configuration to give one.
fn manifested(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    manifest: &Manifest,
    configuration: BTreeMap<String, Formed>,
) -> Option<(Manifested, BTreeMap<Name, Schema>)> {
    let stated = manifest.written();
    let read = manifest.schemas();
    let with = object.get("with").and_then(Value::as_object);
    let with_at = with.map_or_else(|| at.clone(), |_| at.key("with"));
    let mut given = BTreeMap::new();
    for field in &read.stated_by {
        let Some(value) = with.and_then(|with| with.get(field)) else {
            continue;
        };
        match (value, form(value)) {
            (Value::Object(schema), Form::Literal) => {
                given.insert(field.clone(), schema.clone());
            }
            (_, Form::Literal | Form::Expression | Form::NoExpression) => return None,
        }
    }
    let mut schemas = BTreeMap::new();
    for port in &read.ports {
        let schema = stated_port(findings, &with_at, port, &given).ok()?;
        schemas.insert(port.0.clone(), schema);
    }
    let manifested = Manifested {
        timeout_seconds: attempts::timeout_resolved(
            object.get("timeout_seconds"),
            stated.get("timeout_seconds"),
        )?,
        configuration,
        config_schema: read.config.clone()?,
        failures: failures(stated.get("failures"), &read.details)?,
    };
    Some((manifested, schemas))
}

/// Returns the failures that `failures`, a manifest's field as written, states, by error type,
/// each with its `details` as `read`, the schemas that the lock file's check read, holds them;
/// none stated where it is left out (errors §4). None where one is not of its form, or its
/// `details` were not read, which the lock file's check refuses.
fn failures(
    failures: Option<&Value>,
    read: &BTreeMap<ErrorType, Schema>,
) -> Option<BTreeMap<ErrorType, Failure>> {
    let Some(failures) = failures else {
        return Some(BTreeMap::new());
    };
    failures
        .as_object()?
        .iter()
        .map(|(error_type, failure)| {
            let error_type = ErrorType(error_type.clone());
            let description = failure.get("description")?.as_str()?.to_owned();
            let details = match failure.get("details") {
                Some(_) => Some(read.get(&error_type)?.clone()),
                None => None,
            };
            let failure = Failure {
                description,
                details,
            };
            Some((error_type, failure))
        })
        .collect()
}
