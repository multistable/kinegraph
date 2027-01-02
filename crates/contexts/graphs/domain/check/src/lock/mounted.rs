// SPDX-License-Identifier: Apache-2.0
//! The check of the manifest of a mounted process, a process whose manifest names a `runner`
//! (manifest §1): what manifest §7 refuses of it, its examples held to it as `example.rs` says
//! (item 10). What a manifest states whatever its shape is judged in `stated.rs`, and here what a
//! mounted process's alone does: that its `runner` is one that the format names, that it states
//! `timeout_seconds`, and that it holds nothing of a process that takes turns and no `retry`; its
//! ports, no two of one name and one at least of which closes; and its messages, no two of one name.
//! Its `node_ports` are refused as not checked, and nothing inside them is read, so no example is
//! refused for the port that it names where they stand.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use graphs::{Name, Rule};
use pointer::Pointer;
use serde_json::{Map, Value};

use super::stated::{self, Config, Ports, Schemas};
use crate::attempts::{self, positive};
use crate::findings::{Findings, Object};
use crate::read::{self, Reading, Schema};

/// The fields that the manifest of a mounted process takes, and those that it is refused with a
/// sentence of their own: the three of [`NONE_OF`], and `node_ports`, which are not checked
/// (manifest §1).
const MOUNTED: [&str; 17] = [
    "manifest",
    "kind",
    "version",
    "shape",
    "description",
    "config",
    "ports",
    "messages",
    "runner",
    "failures",
    "timeout_seconds",
    "connection",
    "examples",
    "node_ports",
    "node_kinds",
    "state",
    "retry",
];

/// The fields that a mounted process holds none of, each with why (manifest §1, §7, 7 and 9).
const NONE_OF: [(&str, &str); 3] = [
    ("node_kinds", "which only a process that takes turns holds"),
    ("state", "which only a process that takes turns holds"),
    ("retry", "since its work is tried once"),
];

/// The runners that mount work, by name (manifest §1).
const RUNNER: [(&str, ()); 1] = [("temporal", ())];

/// The fields that a process's port takes (manifest §3).
const PORT: [&str; 3] = ["schema", "closes", "cap"];

/// Judges the manifest of a mounted process, `object` at `at`, whose kind's namespace is
/// `namespace` where its kind was read, and returns its schemas that the validator read.
pub(super) fn judge(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    namespace: Option<&str>,
) -> Schemas {
    stated::holds_none(findings, at, object, "A mounted process", &NONE_OF);
    let node_ports = object.contains_key("node_ports");
    if node_ports {
        let message = "This build does not check \"node_ports\".";
        findings.add(at.key("node_ports"), Rule::NotChecked, message.to_owned());
    }
    findings.one_of(at, object, "runner", &RUNNER).ok();
    findings
        .required(at, object, Object::Mounted, "timeout_seconds")
        .ok();
    let messages = object.get("messages");
    let messages = messages.map_or_else(BTreeMap::new, |messages| {
        self::messages(findings, &at.key("messages"), messages)
    });
    let fields = (Object::Mounted, &MOUNTED[..]);
    let read = stated::judge(
        findings,
        at,
        object,
        fields,
        namespace,
        |findings, at, stated, config| {
            let read = ports(findings, at, stated, config);
            Ports {
                named: read.named.filter(|_| !node_ports),
                ..read
            }
        },
    );
    Schemas { messages, ..read }
}

/// Judges what a process's `ports`, at `at`, holds, where the manifest states it: each by a name,
/// none `error` or `failed` and no two the same, the case of letters ignored in both, and at least
/// one that closes, asked where every port's `closes` was read (manifest §3, §7, 8). Of ports that
/// share a name, each after the first is refused at its name, and is judged as any other.
fn ports(
    findings: &mut Findings,
    at: &Pointer,
    stated: Option<&Value>,
    config: Config<'_>,
) -> Ports {
    let mut read = Ports::default();
    let Some(stated) = stated else {
        return read;
    };
    let Some(ports) = stated.as_object() else {
        let message = "A process's \"ports\" is an object of its ports by name, and this value is \
                       not one.";
        findings.add(at.clone(), Rule::WrongForm, message.to_owned());
        return read;
    };
    let mut named = BTreeSet::new();
    let mut firsts: BTreeMap<String, &str> = BTreeMap::new();
    for (name, value) in ports {
        let at = at.key(name);
        if stated::reserved(findings, &at, name) {
            continue;
        }
        let written = name.as_str();
        if let Ok(name) = findings.name(&at, &Value::from(written)) {
            shared(findings, &at, "port", written, &mut firsts);
            port(findings, &at, &name, value, config, &mut read);
            named.insert(name);
        }
    }
    read.named = Some(named);
    let unread = |port: &Value| {
        !port.is_object() || (port.get("closes")).is_some_and(|closes| !closes.is_boolean())
    };
    if !ports.values().any(|port| closes(port) || unread(port)) {
        let message =
            "A process states at least one port that closes, and none of these ports does.";
        findings.add(at.clone(), Rule::FieldNotStated, message.to_owned());
    }
    read
}

/// Refuses the name `written` of a process's `what`, a port or a message, at `at`, where another
/// one of `firsts` has it, the case of letters ignored (manifest §7, 8), and else keeps it among
/// them, by its lower case.
fn shared<'a>(
    findings: &mut Findings,
    at: &Pointer,
    what: &str,
    written: &'a str,
    firsts: &mut BTreeMap<String, &'a str>,
) {
    let first = *firsts
        .entry(written.to_ascii_lowercase())
        .or_insert(written);
    if first != written {
        let message = format!(
            "Another {what} has the name {}, and no two {what}s of a process share a name, the \
             case of letters ignored.",
            Value::from(first)
        );
        findings.add(at.clone(), Rule::StatedTwice, message);
    }
}

/// Judges the port `name` of a process, `value` at `at`: whether it closes, its `cap`, which one
/// that closes has none of, and its schema against `config`, which it keeps in `read` where it was
/// read.
fn port(
    findings: &mut Findings,
    at: &Pointer,
    name: &Name,
    value: &Value,
    config: Config<'_>,
    read: &mut Ports,
) {
    let Ok(port) = findings.object(at, value, Object::ProcessPort, &PORT) else {
        return;
    };
    if port
        .get("closes")
        .is_some_and(|closes| !closes.is_boolean())
    {
        let message = "\"closes\" is true or false, and this value is neither.";
        findings.add(at.key("closes"), Rule::WrongForm, message.to_owned());
    }
    if let Some(cap) = port.get("cap") {
        let at = at.key("cap");
        if closes(value) {
            let message = "A port that closes takes no \"cap\", since it emits once.";
            findings.add(at, Rule::FieldNotTaken, message.to_owned());
        } else {
            attempts::cap(findings, &at, cap).ok();
        }
    }
    read.read(findings, at, name, (Object::ProcessPort, port), config);
}

/// Returns whether `port`, a process's as its manifest writes it, says that it closes: an emission
/// on it is its firing's closing emission (manifest §3).
pub(crate) fn closes(port: &Value) -> bool {
    port.get("closes") == Some(&Value::Bool(true))
}

/// Returns the most emissions that one firing makes on `port`, a process's as its manifest writes
/// it: its `cap`, or 1 where it states none, as a port that closes does (manifest §3); none where
/// it is no whole number of 1 or more, which the check has refused.
pub(crate) fn cap(port: &Value) -> Option<NonZeroU32> {
    port.get("cap").map_or(Some(NonZeroU32::MIN), positive)
}

/// Judges a process's `messages`, at `at`: a schema by each message's name, which is written as a
/// node's id is and is no other message's, the case of letters ignored, and which the validator
/// reads, as `read.rs` reads a schema (manifest §3, §7, 8). Returns each that it read, by name. The
/// schema of a message whose name is none is not read; of messages that share a name, each after
/// the first is refused at its name, and is judged as any other.
fn messages(findings: &mut Findings, at: &Pointer, messages: &Value) -> BTreeMap<Name, Schema> {
    let mut read = BTreeMap::new();
    let Some(messages) = messages.as_object() else {
        let message = "\"messages\" is an object of messages by their names, and this value is not \
                       one.";
        findings.add(at.clone(), Rule::WrongForm, message.to_owned());
        return read;
    };
    let mut firsts = BTreeMap::new();
    for (written, schema) in messages {
        let at = at.key(written);
        let Ok(name) = findings.name(&at, &Value::from(written.as_str())) else {
            continue;
        };
        shared(findings, &at, "message", written, &mut firsts);
        if let Ok(schema) = findings.schema(&at, schema)
            && let Ok(schema) = read::schema(findings, &at, &schema, Reading::Message(&name.0))
        {
            read.insert(name, schema);
        }
    }
    read
}
