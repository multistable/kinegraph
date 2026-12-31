// SPDX-License-Identifier: Apache-2.0
//! The check of an effect's manifest: what manifest §7 refuses of it, its examples held to it
//! as `example.rs` says (item 10), but for the error types that `non_retryable_error_types`
//! names (item 12), which are not checked. What a manifest states whatever its shape is judged in
//! `stated.rs`, and here what an effect's alone does: that it holds none of a process's fields,
//! its one port `main`, and its `retry`.

use std::collections::BTreeSet;

use graphs::{Name, Rule};
use pointer::Pointer;
use serde_json::{Map, Value};

use super::stated::{self, Config, Ports, Schemas};
use crate::attempts;
use crate::check::list;
use crate::findings::{Findings, Object};

/// The fields that an effect's manifest takes, and the five of a process that it is refused
/// with a sentence of their own (manifest §1).
const EFFECT: [&str; 17] = [
    "manifest",
    "kind",
    "version",
    "shape",
    "description",
    "config",
    "ports",
    "failures",
    "retry",
    "timeout_seconds",
    "connection",
    "examples",
    "node_ports",
    "node_kinds",
    "messages",
    "state",
    "runner",
];

/// The fields of a process that an effect holds none of, each with what holds it instead
/// (manifest §7, 6, 7 and 9).
const OF_A_PROCESS: [(&str, &str); 5] = [
    ("node_ports", "which only a process holds"),
    ("node_kinds", "which only a process that takes turns holds"),
    ("messages", "which only a process holds"),
    ("state", "which only a process that takes turns holds"),
    ("runner", "which only a mounted process holds"),
];

/// The fields that an effect's port takes, `closes` and `cap` among them, which it is refused
/// with a sentence of their own (manifest §3).
const PORT: [&str; 3] = ["schema", "closes", "cap"];

/// Judges the manifest of an effect, `object` at `at`, whose kind's namespace is `namespace`
/// where its kind was read, and returns its schemas that the validator read.
pub(super) fn judge(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    namespace: Option<&str>,
) -> Schemas {
    stated::holds_none(findings, at, object, "An effect", &OF_A_PROCESS);
    if let Some(retry) = object.get("retry") {
        self::retry(findings, &at.key("retry"), retry);
    }
    let fields = (Object::Effect, &EFFECT[..]);
    stated::judge(findings, at, object, fields, namespace, ports)
}

/// Judges what an effect's `ports`, at `at`, holds, where the manifest states it: `main` alone,
/// with the schema of what it emits, and no `closes` or `cap` (manifest §3, §7, 8). An effect has
/// that port whatever its manifest states of it.
fn ports(
    findings: &mut Findings,
    at: &Pointer,
    stated: Option<&Value>,
    config: Config<'_>,
) -> Ports {
    let mut read = Ports {
        named: Some(BTreeSet::from([Name::main()])),
        ..Ports::default()
    };
    let Some(stated) = stated else {
        return read;
    };
    let Some(ports) = stated.as_object() else {
        let message = "An effect's \"ports\" is an object of its ports by name, and this value is \
                       not one.";
        findings.add(at.clone(), Rule::WrongForm, message.to_owned());
        return read;
    };
    if !ports.contains_key("main") {
        let message = "An effect states the port \"main\", and these ports do not.";
        findings.add(at.clone(), Rule::FieldNotStated, message.to_owned());
    }
    for (name, port) in ports {
        let at = at.key(name);
        if name == "main" {
            main(findings, &at, port, config, &mut read);
        } else if !stated::reserved(findings, &at, name) {
            let message = "An effect states one port, \"main\", and this is another.";
            findings.add(at, Rule::FieldNotTaken, message.to_owned());
        }
    }
    read
}

/// Judges an effect's port `main`, at `at`, against `config`, and keeps its schema in `read`,
/// where it was read.
fn main(findings: &mut Findings, at: &Pointer, port: &Value, config: Config<'_>, read: &mut Ports) {
    let Ok(port) = findings.object(at, port, Object::Port, &PORT) else {
        return;
    };
    for field in ["closes", "cap"]
        .into_iter()
        .filter(|field| port.contains_key(*field))
    {
        let quoted = Value::from(field);
        let message = format!("A port of an effect takes no {quoted}, since it emits once.");
        findings.add(at.key(field), Rule::FieldNotTaken, message);
    }
    read.read(findings, at, &Name::main(), (Object::Port, port), config);
}

/// Judges what `retry` holds, at `at`: any of its six fields, each of its form (document §2),
/// and `non_retryable_error_types` as a list of texts. Which error types that list names is not
/// judged: a node of the kind is refused as not checked instead.
fn retry(findings: &mut Findings, at: &Pointer, retry: &Value) {
    let Some(retry) = attempts::retry(findings, at, retry) else {
        return;
    };
    if let Some(types) = retry.get("non_retryable_error_types") {
        list(
            findings,
            &at.key("non_retryable_error_types"),
            types,
            |findings, at, value| {
                findings.text(at, value).ok();
            },
        );
    }
}
