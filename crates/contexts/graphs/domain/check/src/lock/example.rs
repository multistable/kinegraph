// SPDX-License-Identifier: Apache-2.0
//! An example in a manifest that the check reads whole, held to the manifest that holds it
//! (manifest §4, §7 item 10): its `with`, a configuration of literals, to `config`, by the
//! validator that the lock file's check read, where nothing in `config` was refused, whose own
//! findings else stand alone; its `port`, one of the kind's own, where the names of all of them
//! were read; and its `output` to the schema of that port, where each position that `x-stated-by`
//! leaves to a node takes the schema that the example's own `with` states there, judged as a
//! node's is, and anything where it states none or one that is refused; by the validator that
//! read the port's schema once, or that read it once with those schemas put in, as a node's is
//! read, where nothing in it was refused, whose own findings else stand alone. It is judged in
//! the order `with`, `port`, `output`, and its findings come in the order that the file writes
//! them, as every finding does. Held by
//! `an_example_is_held_to_config_and_to_the_schema_of_its_port`,
//! `an_example_names_a_port_that_the_kind_states`,
//! `each_example_of_a_mounted_process_is_held_to_its_own_port`,
//! `no_example_is_refused_for_its_port_beside_node_ports`,
//! `a_position_left_to_a_node_takes_what_the_example_s_with_states` and
//! `a_ref_where_the_type_of_a_position_is_read_is_refused_as_not_checked`.

use std::collections::BTreeMap;

use graphs::{Example, Literal, Name, Rule};
use pointer::Pointer;
use serde_json::{Map, Value};
use validator::Validator;

use super::stated::Ports;
use crate::findings::{Findings, Object};
use crate::forms::takes::{self, Because, Takes};
use crate::manifested::{HeldTo, stated_port, stated_schema, unfit};

/// The fields that an example takes (manifest §4).
const EXAMPLE: [&str; 3] = ["with", "port", "output"];

/// What a manifest holds an example to: the validator of its `config`, where it was read and
/// taken; and its ports, each with its schema and its validator, where it was read and taken, and
/// the fields of `config` that `x-stated-by` names in those schemas.
pub(super) struct Holding<'m> {
    /// The validator of `config`, where it was read and nothing in `config` was refused: where
    /// it was, `config`'s own findings stand alone.
    config: Option<&'m Validator>,
    /// The manifest's ports. Of one whose schema was refused, the schema's own findings stand
    /// alone.
    ports: &'m Ports,
}

impl<'m> Holding<'m> {
    /// Returns what a manifest holds an example to: `config`, the validator of its `config`,
    /// where it was read and taken, and `ports`, its ports as they were read.
    pub(super) fn of(config: Option<&'m Validator>, ports: &'m Ports) -> Self {
        Self { config, ports }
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
    let port = (port.ok()).and_then(|port| self::port(findings, &at.key("port"), port, holding));
    let output = findings.required(at, example, Object::Example, "output");
    if let Some((output, port)) = output.ok().zip(port)
        && let Some(schema) = holding.ports.schemas.get(&port)
    {
        let stated = stated.unwrap_or_default();
        let Ok(schema) = stated_port(findings, &at.key("with"), (&port, schema), &stated) else {
            return;
        };
        held(
            findings,
            &at.key("output"),
            output,
            &port,
            schema.validator(),
        );
    }
}

/// Judges an example's `with`, at `at`: an object of literals alone, held to `config` where it
/// was read, and each field that holds a schema for a position of a port judged as a node's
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
        findings.add(at.clone(), Rule::WrongForm, message.to_owned());
        return None;
    };
    let literal = Takes::Literal(Because::Example);
    if takes::formed(findings, at, with, literal, None).is_err() {
        return Some(BTreeMap::new());
    }
    if let Some(validator) = holding.config {
        for unmet in validator.unmet(with) {
            let (place, message) = unfit(at, &unmet, HeldTo::Config);
            findings.add(place, Rule::DoesNotPass, message);
        }
    }
    let stated = (holding.ports.stated_by.iter())
        .filter_map(|field| {
            let schema = object.get(field)?.as_object()?;
            stated_schema(findings, &at.key(field), schema).then(|| (field.clone(), schema.clone()))
        })
        .collect();
    Some(stated)
}

/// Judges an example's `port`, at `at`: a name, and, where the names of the kind's ports were all
/// read, one of them. Returns it where it was not refused.
fn port(
    findings: &mut Findings,
    at: &Pointer,
    port: &Value,
    holding: &Holding<'_>,
) -> Option<Name> {
    let port = findings.name(at, port).ok()?;
    let named = holding.ports.named.as_ref();
    if named.is_none_or(|named| named.contains(&port)) {
        return Some(port);
    }
    let quoted = Value::from(port.0);
    let message =
        format!("An example names a port of the kind's, and the kind states no {quoted}.");
    findings.add(at.clone(), Rule::UnknownReference, message);
    None
}

/// Adds a finding at each place in `output`, an example's at `at`, where it does not fit the
/// schema of `port`, by `validator`, which read it with each position that `x-stated-by` leaves
/// to a node taking the schema that the example states there, as [`stated_port`] reads it.
fn held(findings: &mut Findings, at: &Pointer, output: &Value, port: &Name, validator: &Validator) {
    for unmet in validator.unmet(output) {
        let (place, message) = unfit(at, &unmet, HeldTo::Port(&port.0));
        findings.add(place, Rule::DoesNotPass, message);
    }
}

/// Returns the examples of a manifest, `object`, as the formats state one, in the
/// order that it writes them: each that is of its form, which the lock file's check refuses
/// where one is not.
pub(super) fn examples(object: &Map<String, Value>) -> Vec<Example> {
    let examples = object.get("examples").and_then(Value::as_array);
    (examples.into_iter().flatten())
        .filter_map(|example| {
            let with = example.get("with")?.as_object()?;
            let with = (with.iter())
                .map(|(key, value)| Some((key.clone(), Literal::of(value)?)))
                .collect::<Option<_>>()?;
            Some(Example {
                with: graphs::Object(with),
                port: Name(example.get("port")?.as_str()?.to_owned()),
                output: example.get("output")?.clone(),
            })
        })
        .collect()
}
