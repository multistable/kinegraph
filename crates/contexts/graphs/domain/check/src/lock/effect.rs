// SPDX-License-Identifier: Apache-2.0
//! The check of an effect's manifest: what manifest §7 refuses of it, but for its examples'
//! ports and values (item 10), the arm of item 11 for an error type that the engine makes, and
//! the error types that `non_retryable_error_types` names (item 12).

use pointer::Pointer;
use serde_json::{Map, Value};

use super::schemas;
use crate::check::list;
use crate::findings::{Findings, Object, expression};
use crate::names;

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
    ("node_ports", "only a process holds"),
    ("node_kinds", "only a process that takes turns holds"),
    ("messages", "only a process holds"),
    ("state", "only a process that takes turns holds"),
    ("runner", "only a mounted process holds"),
];

/// The fields that an effect's port takes, `closes` and `cap` among them, which it is refused
/// with a sentence of their own (manifest §3).
const PORT: [&str; 3] = ["schema", "closes", "cap"];

/// The fields that a failure takes (errors §4).
const FAILURE: [&str; 2] = ["description", "details"];

/// The fields that `retry` takes (document §2).
const RETRY: [&str; 6] = [
    "attempts",
    "first_seconds",
    "factor",
    "non_retryable_error_types",
    "exhausted",
    "hold_seconds",
];

/// The fields that an example takes (manifest §4).
const EXAMPLE: [&str; 3] = ["with", "port", "output"];

/// What `x-takes` says that a position takes (manifest §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Takes {
    /// A literal or an expression.
    Expression,
    /// A literal, a template or an expression.
    Template,
    /// The read of a secret, alone.
    Secret,
}

/// What `x-takes` says, by name.
const TAKES: [(&str, Takes); 3] = [
    ("expression", Takes::Expression),
    ("template", Takes::Template),
    ("secret", Takes::Secret),
];

/// What follows a node's last failed attempt, by name (document §2).
const EXHAUSTED: [(&str, ()); 2] = [("fail", ()), ("hold", ())];

/// Whether a node of the kind names a connection, by name (providers §3).
const CONNECTION: [(&str, ()); 2] = [("required", ()), ("optional", ())];

/// The longest that a held firing waits for a person, in seconds (document §2).
const LONGEST_HOLD: f64 = 2_592_000.0;

/// Judges the manifest of an effect, `object` at `at`, whose kind's namespace is `namespace`
/// where its kind was read.
pub(super) fn judge(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    namespace: Option<&str>,
) {
    findings.takes(at, object, Object::Effect, &EFFECT);
    let format = findings.required(at, object, Object::Effect, "manifest");
    if format.is_some_and(|format| format.as_f64() != Some(1.0)) {
        let message = "This format is at version 1, and the manifest states another.";
        findings.add(at.key("manifest"), message.to_owned());
    }
    if let Some(description) = findings.required(at, object, Object::Effect, "description") {
        findings.text(&at.key("description"), description);
    }
    for (field, who) in OF_A_PROCESS {
        if object.contains_key(field) {
            let quoted = Value::from(field);
            let message = format!("An effect holds no {quoted}, which {who}.");
            findings.add(at.key(field), message);
        }
    }
    let config_at = at.key("config");
    let config = findings.required(at, object, Object::Effect, "config");
    let config = config.and_then(|config| findings.schema(&config_at, config));
    let config = config.filter(|config| configuration(findings, &config_at, config));
    if let Some(ports) = findings.required(at, object, Object::Effect, "ports") {
        let config = config.as_ref().map(|config| (&config_at, config));
        self::ports(findings, &at.key("ports"), ports, config);
    }
    if let Some(failures) = object.get("failures") {
        self::failures(findings, &at.key("failures"), failures, namespace);
    }
    if let Some(retry) = object.get("retry") {
        self::retry(findings, &at.key("retry"), retry);
    }
    let timeout = object.get("timeout_seconds");
    if timeout.is_some_and(|timeout| !whole(timeout, 1.0, f64::INFINITY)) {
        let message = "\"timeout_seconds\" is a whole number of seconds of 1 or more, and this value \
                       is not one.";
        findings.add(at.key("timeout_seconds"), message.to_owned());
    }
    findings.one_of(at, object, "connection", &CONNECTION);
    if let Some(examples) = object.get("examples") {
        list(findings, &at.key("examples"), examples, example);
    }
}

/// Returns whether `value` is a whole number from `least` to `most`, compared as a double.
fn whole(value: &Value, least: f64, most: f64) -> bool {
    value
        .as_f64()
        .is_some_and(|number| number.fract() == 0.0 && (least..=most).contains(&number))
}

/// Returns whether `value` is a number of `least` or more, compared as a double.
fn at_least(value: &Value, least: f64) -> bool {
    value.as_f64().is_some_and(|number| number >= least)
}

/// Judges `config`, at `at`: the schema of an exact object, and what each `x-takes` in it says
/// (manifest §2, §7, 3 and 4). Returns whether its fields were read: where a `$ref` gives it
/// its type, they were not.
fn configuration(findings: &mut Findings, at: &Pointer, config: &Map<String, Value>) -> bool {
    let exact = schemas::object(config)
        && config.get("additionalProperties") == Some(&Value::Bool(false))
        && !config.contains_key("patternProperties");
    let unread = schemas::unread(findings, at, config);
    if !unread && !exact {
        let message = "\"config\" is the schema of an exact object, which says \"type\": \
                       \"object\" and \"additionalProperties\": false, with no \
                       \"patternProperties\", and this schema does not.";
        findings.add(at.clone(), message.to_owned());
    }
    schemas::positions(config, at, &mut |position, at| {
        let read = match findings.one_of(at, position, "x-takes", &TAKES) {
            Some(Takes::Template) => ("\"template\"", "a template gives text"),
            Some(Takes::Secret) => ("\"secret\"", "a secret is text"),
            Some(Takes::Expression) | None => return,
        };
        if schemas::unread(findings, at, position) || schemas::takes_text(position) {
            return;
        }
        let (quoted, gives) = read;
        let message =
            format!("\"x-takes\" says {quoted} at a position that text does not fit, and {gives}.");
        findings.add(at.key("x-takes"), message);
    });
    !unread
}

/// Judges an effect's `ports`, at `at`: `main` alone, with the schema of what it emits, and no
/// `closes` or `cap`; and each `x-stated-by` in that schema, against `config` and where it
/// stands, where its fields were read (manifest §3, §7, 5 and 8).
fn ports(
    findings: &mut Findings,
    at: &Pointer,
    ports: &Value,
    config: Option<(&Pointer, &Map<String, Value>)>,
) {
    let Some(ports) = ports.as_object() else {
        let message = "An effect's \"ports\" is an object of its ports by name, and this value is \
                       not one.";
        findings.add(at.clone(), message.to_owned());
        return;
    };
    if !ports.contains_key("main") {
        let message = "An effect states the port \"main\", and these ports do not.";
        findings.add(at.clone(), message.to_owned());
    }
    for (name, port) in ports {
        let at = at.key(name);
        if name == "main" {
            main(findings, &at, port, config);
        } else if name == "error" || name == "failed" {
            let quoted = Value::from(name.as_str());
            let message =
                format!("A manifest states no port named {quoted}, which its shape gives it.");
            findings.add(at, message);
        } else {
            let message = "An effect states one port, \"main\", and this is another.";
            findings.add(at, message.to_owned());
        }
    }
}

/// Judges an effect's port `main`, at `at`, against `config` and where it stands, where it was
/// read.
fn main(
    findings: &mut Findings,
    at: &Pointer,
    port: &Value,
    config: Option<(&Pointer, &Map<String, Value>)>,
) {
    let Some(port) = findings.object(at, port, Object::Port, &PORT) else {
        return;
    };
    for field in ["closes", "cap"]
        .into_iter()
        .filter(|field| port.contains_key(*field))
    {
        let quoted = Value::from(field);
        let message = format!("A port of an effect takes no {quoted}, since it emits once.");
        findings.add(at.key(field), message);
    }
    let schema = findings.required(at, port, Object::Port, "schema");
    let Some(schema) = schema.and_then(|schema| findings.schema(&at.key("schema"), schema)) else {
        return;
    };
    schemas::positions(&schema, &at.key("schema"), &mut |position, at| {
        let Some(stated_by) = position.get("x-stated-by") else {
            return;
        };
        let at = at.key("x-stated-by");
        let Some(name) = stated_by.as_str() else {
            let message = "\"x-stated-by\" names a field of \"config\", and this value is no text.";
            findings.add(at, message.to_owned());
            return;
        };
        let Some((config_at, config)) = config else {
            return;
        };
        let quoted = Value::from(name);
        let declared = config.get("properties").and_then(Value::as_object);
        let Some(field) = declared.and_then(|declared| declared.get(name)) else {
            let message = format!(
                "\"x-stated-by\" names a field that \"config\" declares, and it declares no {quoted}."
            );
            findings.add(at, message);
            return;
        };
        let field = field.as_object();
        let field_at = config_at.key("properties").key(name);
        let unread = field.is_some_and(|field| schemas::unread(findings, &field_at, field));
        if !unread && !field.is_some_and(schemas::object) {
            let message = format!(
                "\"x-stated-by\" names a field that holds an object, and {quoted} does not."
            );
            findings.add(at.clone(), message);
        }
        let mut covered = [Some(config), field].into_iter().flatten();
        if covered.any(|schema| schema.contains_key("x-takes")) {
            let message = format!(
                "\"x-stated-by\" names a field that takes no expression, and {quoted} takes one."
            );
            findings.add(at, message);
        }
    });
}

/// Judges an effect's `failures`, at `at`: each by an error type that opens with the kind's
/// `namespace`, where it was read, with a description and the schema of an object's details
/// (manifest §7, 11; errors §2, §4).
fn failures(findings: &mut Findings, at: &Pointer, failures: &Value, namespace: Option<&str>) {
    let Some(failures) = failures.as_object() else {
        let message = "\"failures\" is an object of failures by their error types, and this value \
                       is not one.";
        findings.add(at.clone(), message.to_owned());
        return;
    };
    for (error_type, failure) in failures {
        let at = at.key(error_type);
        if !names::error_type(error_type) {
            let message = "This is not an error type, which is two or more parts joined by dots, \
                           each a lower-case letter and then lower-case letters, digits and `_`.";
            findings.add(at.clone(), message.to_owned());
        } else if let Some(namespace) = namespace
            && error_type.split('.').next() != Some(namespace)
        {
            let quoted = Value::from(namespace);
            let message = format!(
                "A kind's own error type opens with its namespace, {quoted}, and this one does not."
            );
            findings.add(at.clone(), message);
        }
        let Some(failure) = findings.object(&at, failure, Object::Failure, &FAILURE) else {
            continue;
        };
        if let Some(description) = findings.required(&at, failure, Object::Failure, "description") {
            findings.text(&at.key("description"), description);
        }
        let details = failure.get("details");
        let details = details.and_then(|details| findings.schema(&at.key("details"), details));
        let details =
            details.filter(|details| !schemas::unread(findings, &at.key("details"), details));
        if details.is_some_and(|details| !schemas::object(&details)) {
            let message = "An error's details are an object, and this schema's \"type\" does not \
                           say \"object\".";
            findings.add(at.key("details"), message.to_owned());
        }
    }
}

/// Returns whether a value is of a field's form.
type Fits = fn(&Value) -> bool;

/// Judges what `retry` holds, at `at`: any of its six fields, each of its form (document §2).
fn retry(findings: &mut Findings, at: &Pointer, retry: &Value) {
    let Some(retry) = findings.object(at, retry, Object::Retry, &RETRY) else {
        return;
    };
    let forms: [(&str, Fits, &str); 4] = [
        (
            "attempts",
            |value| whole(value, 1.0, f64::INFINITY),
            "a whole number of 1 or more",
        ),
        (
            "first_seconds",
            |value| at_least(value, 0.0),
            "a number of 0 or more",
        ),
        (
            "factor",
            |value| at_least(value, 1.0),
            "a number of 1 or more",
        ),
        (
            "hold_seconds",
            |value| whole(value, 60.0, LONGEST_HOLD),
            "a whole number of seconds from 60 to 2,592,000",
        ),
    ];
    for (field, fits, form) in forms {
        if retry.get(field).is_some_and(|value| !fits(value)) {
            let quoted = Value::from(field);
            let message = format!("{quoted} is {form}, and this value is not one.");
            findings.add(at.key(field), message);
        }
    }
    findings.one_of(at, retry, "exhausted", &EXHAUSTED);
    if let Some(types) = retry.get("non_retryable_error_types") {
        list(
            findings,
            &at.key("non_retryable_error_types"),
            types,
            |findings, at, value| {
                findings.text(at, value);
            },
        );
    }
}

/// Judges an example, at `at`: a configuration of literals, a port by its name, and what the
/// port gave (manifest §4).
fn example(findings: &mut Findings, at: &Pointer, value: &Value) {
    let Some(example) = findings.object(at, value, Object::Example, &EXAMPLE) else {
        return;
    };
    if let Some(with) = findings.required(at, example, Object::Example, "with") {
        if with.is_object() {
            literals(findings, &at.key("with"), with);
        } else {
            let message = "An example's \"with\" is an object, and this value is not one.";
            findings.add(at.key("with"), message.to_owned());
        }
    }
    if let Some(port) = findings.required(at, example, Object::Example, "port") {
        findings.name(&at.key("port"), port);
    }
    findings.required(at, example, Object::Example, "output");
}

/// Adds a finding at each object in `value`, at `at`, that is written as an expression is: an
/// example's configuration has its reads resolved, so it holds literals alone (manifest §4).
fn literals(findings: &mut Findings, at: &Pointer, value: &Value) {
    if expression(value) {
        let message = "An example's configuration holds literals alone, and this object is \
                       written as an expression is.";
        findings.add(at.clone(), message.to_owned());
        return;
    }
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                literals(findings, &at.key(key), value);
            }
        }
        Value::Array(items) => {
            for (index, value) in items.iter().enumerate() {
                literals(findings, &at.index(index), value);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}
