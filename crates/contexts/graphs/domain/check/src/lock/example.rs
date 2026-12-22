// SPDX-License-Identifier: Apache-2.0
//! An example in an effect's manifest, held to the manifest that holds it (manifest §4, §7 item
//! 10): its `with`, a configuration of literals, to `config`, by the validator that the lock
//! file's check read, where nothing in `config` was refused, whose own findings else stand
//! alone; its `port`, one of the kind's own; and its `output` to the schema of that port, where
//! each position that `x-stated-by` leaves to a node takes the schema that the example's own
//! `with` states there, judged as a node's is, and anything where it states none or one that is
//! refused; by the validator that read `main` once, where nothing in it was refused, whose own
//! findings else stand alone. It is judged in the order `with`, `port`, `output`, and its findings come in the
//! order that the file writes them, as every finding does. Held by
//! `an_example_is_held_to_config_and_to_the_schema_of_its_port`,
//! `an_example_names_a_port_that_the_kind_states`,
//! `a_position_left_to_a_node_takes_what_the_example_s_with_states` and
//! `a_ref_where_the_type_of_a_position_is_read_is_refused_as_not_checked`.

use std::collections::{BTreeMap, BTreeSet};

use graphs::{Example, Literal, Name};
use pointer::Pointer;
use serde_json::{Map, Value};
use validator::Validator;

use super::schemas;
use crate::findings::{Findings, Object};
use crate::forms::{Form, NO_EXPRESSION, form};
use crate::manifested::{HeldTo, stated_by, stated_schema, unfit};

/// The fields that an example takes (manifest §4).
const EXAMPLE: [&str; 3] = ["with", "port", "output"];

/// What an effect's manifest holds an example to: the validator of its `config`, where it was
/// read and taken; the schema of its port `main` and its validator, where it was read and
/// taken; and the fields of `config` that `x-stated-by` names in that schema.
pub(super) struct Holding<'m> {
    /// The validator of `config`, where it was read and nothing in `config` was refused: where
    /// it was, `config`'s own findings stand alone.
    config: Option<&'m Validator>,
    /// The schema of `main` and its validator, where it was read and nothing in it was refused:
    /// where it was, its own findings stand alone.
    main: Option<(&'m Map<String, Value>, &'m Validator)>,
    /// The fields of `config` that hold a schema for a position of `main`.
    stated_by: BTreeSet<String>,
}

impl<'m> Holding<'m> {
    /// Returns what the effect's manifest `object` holds an example to, with `config` and
    /// `main`, the validators of its `config` and of the schema of `main`, each where it was read
    /// and taken.
    pub(super) fn of(
        object: &'m Map<String, Value>,
        config: Option<&'m Validator>,
        main: Option<&'m Validator>,
    ) -> Self {
        let schema = (object.get("ports"))
            .and_then(|ports| ports.get("main"))
            .and_then(|main| main.get("schema"))
            .and_then(Value::as_object);
        Self {
            config,
            main: schema.zip(main),
            stated_by: stated_by(object),
        }
    }
}

/// Judges an example, at `at`: a configuration of literals held to `config`, a port of the
/// kind's own, and what the port gave held to its schema.
pub(super) fn judge(findings: &mut Findings, at: &Pointer, value: &Value, holding: &Holding<'_>) {
    let Ok(example) = findings.object(at, value, Object::Example, &EXAMPLE) else {
        return;
    };
    let with = findings.required(at, example, Object::Example, "with");
    let stated = with
        .ok()
        .and_then(|with| configuration(findings, &at.key("with"), with, holding));
    let port = findings.required(at, example, Object::Example, "port");
    let main = port.is_ok_and(|port| self::port(findings, &at.key("port"), port));
    let output = findings.required(at, example, Object::Example, "output");
    if let Some((output, main)) = output.ok().filter(|_| main).zip(holding.main) {
        held(
            findings,
            &at.key("output"),
            output,
            main,
            &stated.unwrap_or_default(),
        );
    }
}

/// Judges an example's `with`, at `at`: an object of literals alone, held to `config` where it
/// was read, and each field that holds a schema for a position of `main` judged as a node's
/// is, where it is an object, which `config` takes there. Returns the schema that each such
/// field states and that is not refused; none where `with` is no object.
fn configuration(
    findings: &mut Findings,
    at: &Pointer,
    with: &Value,
    holding: &Holding<'_>,
) -> Option<BTreeMap<String, Map<String, Value>>> {
    let Some(object) = with.as_object() else {
        let message = "An example's \"with\" is an object, and this value is not one.";
        findings.add(at.clone(), message.to_owned());
        return None;
    };
    if !literals(findings, at, with) {
        return Some(BTreeMap::new());
    }
    if let Some(validator) = holding.config {
        for unmet in validator.unmet(with) {
            let (place, message) = unfit(at, with, &unmet, HeldTo::Config);
            findings.add(place, message);
        }
    }
    let stated = (holding.stated_by.iter())
        .filter_map(|field| {
            let schema = object.get(field)?.as_object()?;
            stated_schema(findings, &at.key(field), schema).then(|| (field.clone(), schema.clone()))
        })
        .collect();
    Some(stated)
}

/// Judges an example's `port`, at `at`: a name, and one that the kind states. Returns whether
/// it is `main`, the one port of an effect. A port that an example's own `with` states is a
/// process's (manifest §3), and this build checks no process's manifest.
fn port(findings: &mut Findings, at: &Pointer, port: &Value) -> bool {
    let Ok(Name(name)) = findings.name(at, port) else {
        return false;
    };
    if name == "main" {
        return true;
    }
    let quoted = Value::from(name);
    let message =
        format!("An example names a port of the kind's, and the kind states no {quoted}.");
    findings.add(at.clone(), message);
    false
}

/// Adds a finding at each place in `output`, an example's at `at`, where it does not fit
/// `main`'s schema, by its validator, each position that `x-stated-by` leaves to a node taking
/// the schema that `stated` gives its field, which the one judge read, or anything where it
/// gives none. Where `main` leaves no position to a node, its own validator holds `output`;
/// else the two, each read and both of 2020-12, the one draft of a port's schema that leaves a
/// position to a node, are read as one.
fn held(
    findings: &mut Findings,
    at: &Pointer,
    output: &Value,
    (main, validator): (&Map<String, Value>, &Validator),
    stated: &BTreeMap<String, Map<String, Value>>,
) {
    let mut marked = false;
    let schema = schemas::replaced(main, &mut |position| {
        let field = position.get("x-stated-by")?.as_str()?;
        marked = true;
        Some(stated.get(field).cloned().unwrap_or_default())
    });
    let replaced = (marked)
        .then(|| Validator::new(&Value::Object(schema)).ok())
        .flatten();
    let validator = replaced.as_ref().unwrap_or(validator);
    for unmet in validator.unmet(output) {
        let (place, message) = unfit(at, output, &unmet, HeldTo::Port("main"));
        findings.add(place, message);
    }
}

/// Adds a finding at each object in `value`, at `at`, that is written as an expression is: an
/// example's configuration has its reads resolved, so it holds literals alone (manifest §4).
/// Returns whether it adds none.
fn literals(findings: &mut Findings, at: &Pointer, value: &Value) -> bool {
    match form(value) {
        Form::Literal => {}
        Form::Expression => {
            let message = "An example's configuration holds literals alone, and this object is \
                           written as an expression is.";
            findings.add(at.clone(), message.to_owned());
            return false;
        }
        Form::NoExpression => {
            findings.add(at.clone(), NO_EXPRESSION.to_owned());
            return false;
        }
    }
    match value {
        Value::Object(object) => {
            let each: Vec<bool> = (object.iter())
                .map(|(key, value)| literals(findings, &at.key(key), value))
                .collect();
            each.into_iter().all(|literal| literal)
        }
        Value::Array(items) => {
            let each: Vec<bool> = (items.iter().enumerate())
                .map(|(index, value)| literals(findings, &at.index(index), value))
                .collect();
            each.into_iter().all(|literal| literal)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => true,
    }
}

/// Returns the examples of an effect's manifest, `object`, as the formats state one, in the
/// order that it writes them: each that is of its form, which the lock file's check refuses
/// where one is not.
pub(super) fn examples(object: &Map<String, Value>) -> Vec<Example> {
    let examples = object.get("examples").and_then(Value::as_array);
    (examples.into_iter().flatten())
        .filter_map(|example| {
            let with = example.get("with")?.as_object()?;
            Some(Example {
                with: graphs::Object(
                    with.iter()
                        .map(|(key, value)| (key.clone(), literal(value)))
                        .collect(),
                ),
                port: Name(example.get("port")?.as_str()?.to_owned()),
                output: example.get("output")?.clone(),
            })
        })
        .collect()
}

/// Returns `value`, which holds no expression, as a literal.
fn literal(value: &Value) -> Literal {
    match value {
        Value::Null => Literal::Null,
        Value::Bool(boolean) => Literal::Boolean(*boolean),
        Value::Number(number) => Literal::Number(number.clone()),
        Value::String(text) => Literal::Text(text.clone()),
        Value::Array(items) => Literal::List(items.iter().map(literal).collect()),
        Value::Object(object) => Literal::Object(graphs::Object(
            object
                .iter()
                .map(|(key, value)| (key.clone(), literal(value)))
                .collect(),
        )),
    }
}
