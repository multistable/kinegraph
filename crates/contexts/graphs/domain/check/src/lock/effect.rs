// SPDX-License-Identifier: Apache-2.0
//! The check of an effect's manifest: what manifest §7 refuses of it, its examples held to it
//! as `example.rs` says (item 10), but for the error types that `non_retryable_error_types`
//! names (item 12), which are not checked.

use std::collections::{BTreeMap, BTreeSet};

use graphs::{EngineErrorType, ErrorType, Rule};
use number::{Whole, whole_number};
use pointer::Pointer;
use serde_json::{Map, Value};

use super::example::{self, Holding};
use super::schemas;
use crate::attempts;
use crate::check::list;
use crate::findings::{Findings, Object};
use crate::forms::takes::{self, Takes};
use crate::read::{self, Reading, Schema};

/// The schemas of an effect's manifest that the validator read, each once and each where it was
/// read: `config`, the schema of `main`, and the `details` of each failure that states them, by
/// error type; and the fields of `config` that `x-stated-by` names in the schema of `main`, read
/// in the one walk that judges each. A node's effect takes them from here; none are of a
/// process's or a trigger's manifest, whose schemas are not read.
#[derive(Debug, Clone, Default)]
pub(crate) struct Schemas {
    /// The kind's `config`.
    pub(crate) config: Option<Schema>,
    /// The schema of the port `main`.
    pub(crate) main: Option<Schema>,
    /// The `details` of each failure that states them, by error type.
    pub(crate) details: BTreeMap<ErrorType, Schema>,
    /// The fields of `config` that `x-stated-by` names in the schema of `main`, each of which
    /// holds a schema on a node (manifest §3).
    pub(crate) stated_by: BTreeSet<String>,
}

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

/// Whether a node of the kind names a connection, by name (providers §3).
const CONNECTION: [(&str, ()); 2] = [("required", ()), ("optional", ())];

/// Judges the manifest of an effect, `object` at `at`, whose kind's namespace is `namespace`
/// where its kind was read, and returns its schemas that the validator read.
pub(super) fn judge(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    namespace: Option<&str>,
) -> Schemas {
    findings.takes(at, object, Object::Effect, &EFFECT);
    let format = findings
        .required(at, object, Object::Effect, "manifest")
        .ok()
        .map(|format| format.as_number().and_then(whole_number));
    if format.is_some_and(|format| format != Some(Whole::Unsigned(1))) {
        let message = "This format is at version 1, and the manifest states another.";
        findings.add(
            at.key("manifest"),
            Rule::WrongFormatVersion,
            message.to_owned(),
        );
    }
    if let Ok(description) = findings.required(at, object, Object::Effect, "description") {
        findings.text(&at.key("description"), description).ok();
    }
    for (field, who) in OF_A_PROCESS {
        if object.contains_key(field) {
            let quoted = Value::from(field);
            let message = format!("An effect holds no {quoted}, which {who}.");
            findings.add(at.key(field), Rule::FieldNotTaken, message);
        }
    }
    let config_at = at.key("config");
    let config = findings.required(at, object, Object::Effect, "config").ok();
    let config = config.and_then(|config| findings.schema(&config_at, config).ok());
    let read_config = config
        .as_ref()
        .and_then(|config| read::schema(findings, &config_at, config, Reading::Config).ok());
    let config = config.filter(|config| configuration(findings, &config_at, config));
    let (mut main, mut stated_by) = (None, BTreeSet::new());
    if let Ok(ports) = findings.required(at, object, Object::Effect, "ports") {
        let config = config.as_ref().map(|config| (&config_at, config));
        (main, stated_by) = self::ports(findings, &at.key("ports"), ports, config);
    }
    let details = object
        .get("failures")
        .map_or_else(BTreeMap::new, |failures| {
            self::failures(findings, &at.key("failures"), failures, namespace)
        });
    if let Some(retry) = object.get("retry") {
        self::retry(findings, &at.key("retry"), retry);
    }
    if let Some(timeout) = object.get("timeout_seconds") {
        attempts::timeout(findings, &at.key("timeout_seconds"), timeout);
    }
    findings.one_of(at, object, "connection", &CONNECTION).ok();
    if let Some(examples) = object.get("examples") {
        let config = (read_config.as_ref())
            .filter(|_| !findings.within(&config_at))
            .map(Schema::validator);
        let holding = Holding::of(config, main.as_ref(), &stated_by);
        list(
            findings,
            &at.key("examples"),
            examples,
            |findings, at, value| {
                example::judge(findings, at, value, &holding);
            },
        );
    }
    Schemas {
        config: read_config,
        main,
        details,
        stated_by,
    }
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
        findings.add(at.clone(), Rule::SchemaNotTaken, message.to_owned());
    }
    schemas::positions(config, at, &mut |position, at| {
        let read = match findings
            .one_of(at, position, "x-takes", &takes::said())
            .ok()
            .flatten()
        {
            Some(Takes::Template) => ("\"template\"", "a template gives text"),
            Some(Takes::Secret) => ("\"secret\"", "a secret is text"),
            Some(Takes::Expression | Takes::Literal(_)) | None => return,
        };
        if schemas::unread(findings, at, position) || schemas::takes_text(position) {
            return;
        }
        let (quoted, gives) = read;
        let message =
            format!("\"x-takes\" says {quoted} at a position that text does not fit, and {gives}.");
        findings.add(at.key("x-takes"), Rule::SchemaNotTaken, message);
    });
    !unread
}

/// Judges an effect's `ports`, at `at`: `main` alone, with the schema of what it emits, and no
/// `closes` or `cap`; and each `x-stated-by` in that schema, alone in its position, against
/// `config` where its fields were read (manifest §3, §7, 5 and 8). Where that schema leaves a
/// position to the node, each `$schema` in it is the one text of [`DRAFT`]. Returns `main`'s
/// schema with its validator, where it was read: none where a finding stands at or inside it;
/// and the fields that `x-stated-by` names in that schema, as [`main`] reads them.
fn ports(
    findings: &mut Findings,
    at: &Pointer,
    ports: &Value,
    config: Option<(&Pointer, &Map<String, Value>)>,
) -> (Option<Schema>, BTreeSet<String>) {
    let Some(ports) = ports.as_object() else {
        let message = "An effect's \"ports\" is an object of its ports by name, and this value is \
                       not one.";
        findings.add(at.clone(), Rule::WrongForm, message.to_owned());
        return (None, BTreeSet::new());
    };
    let mut read = (None, BTreeSet::new());
    if !ports.contains_key("main") {
        let message = "An effect states the port \"main\", and these ports do not.";
        findings.add(at.clone(), Rule::FieldNotStated, message.to_owned());
    }
    for (name, port) in ports {
        let at = at.key(name);
        if name == "main" {
            read = main(findings, &at, port, config);
        } else if name == "error" || name == "failed" {
            let quoted = Value::from(name.as_str());
            let message =
                format!("A manifest states no port named {quoted}, which its shape gives it.");
            findings.add(at, Rule::PortReserved, message);
        } else {
            let message = "An effect states one port, \"main\", and this is another.";
            findings.add(at, Rule::FieldNotTaken, message.to_owned());
        }
    }
    read
}

/// Judges an effect's port `main`, at `at`, against `config` and where it stands, where it was
/// read. Returns its schema with its validator, read once, as `read.rs` reads a schema, where
/// nothing in it was refused before; none where it was not read, whose findings stand alone.
/// Returns beside it each field that an `x-stated-by` in the schema names by a text, whether or
/// not `config` declares it: the one walk of the check that reads them.
fn main(
    findings: &mut Findings,
    at: &Pointer,
    port: &Value,
    config: Option<(&Pointer, &Map<String, Value>)>,
) -> (Option<Schema>, BTreeSet<String>) {
    let mut named = BTreeSet::new();
    let Ok(port) = findings.object(at, port, Object::Port, &PORT) else {
        return (None, named);
    };
    for field in ["closes", "cap"]
        .into_iter()
        .filter(|field| port.contains_key(*field))
    {
        let quoted = Value::from(field);
        let message = format!("A port of an effect takes no {quoted}, since it emits once.");
        findings.add(at.key(field), Rule::FieldNotTaken, message);
    }
    let schema = findings.required(at, port, Object::Port, "schema").ok();
    let schema = schema.and_then(|schema| findings.schema(&at.key("schema"), schema).ok());
    let Some(schema) = schema else {
        return (None, named);
    };
    let mut marked = false;
    schemas::positions(&schema, &at.key("schema"), &mut |position, at| {
        let Some(stated_by) = position.get("x-stated-by") else {
            return;
        };
        marked = true;
        for keyword in position.keys().filter(|keyword| *keyword != "x-stated-by") {
            let quoted = Value::from(keyword.as_str());
            let message = format!(
                "A position that \"x-stated-by\" leaves to the node holds that keyword and no \
                 other, and {quoted} stands beside it."
            );
            findings.add(at.key(keyword), Rule::FieldNotTaken, message);
        }
        let at = at.key("x-stated-by");
        let Some(name) = stated_by.as_str() else {
            let message = "\"x-stated-by\" names a field of \"config\", and this value is no text.";
            findings.add(at, Rule::WrongForm, message.to_owned());
            return;
        };
        named.insert(name.to_owned());
        let Some((config_at, config)) = config else {
            return;
        };
        let quoted = Value::from(name);
        let declared = config.get("properties").and_then(Value::as_object);
        let Some(field) = declared.and_then(|declared| declared.get(name)) else {
            let message = format!(
                "\"x-stated-by\" names a field that \"config\" declares, and it declares no {quoted}."
            );
            findings.add(at, Rule::UnknownReference, message);
            return;
        };
        let field = field.as_object();
        let field_at = config_at.key("properties").key(name);
        let unread = field.is_some_and(|field| schemas::unread(findings, &field_at, field));
        if !unread && !field.is_some_and(schemas::object) {
            let message = format!(
                "\"x-stated-by\" names a field that holds an object, and {quoted} does not."
            );
            findings.add(at.clone(), Rule::SchemaNotTaken, message);
        }
        let mut covered = [Some(config), field].into_iter().flatten();
        if covered.any(|schema| schema.contains_key("x-takes")) {
            let message = format!(
                "\"x-stated-by\" names a field that takes no expression, and {quoted} takes one."
            );
            findings.add(at, Rule::SchemaNotTaken, message);
        }
    });
    if marked {
        drafted(findings, &at.key("schema"), &schema);
    }
    let at = at.key("schema");
    let read = (!findings.within(&at))
        .then(|| read::schema(findings, &at, &schema, Reading::Main).ok())
        .flatten();
    (read, named)
}

/// The one text of `$schema` that this build takes in a port's schema that leaves a position to
/// the node: 2020-12's, by which a schema that a node states is read (types §2.1). Which other
/// texts name that draft is not asked: every other text is refused, whatever draft it names.
const DRAFT: &str = "https://json-schema.org/draft/2020-12/schema";

/// Adds a finding at each `$schema` of `schema`, a port's schema at `at` that leaves a position
/// to the node, at any of its positions, that is not the one text [`DRAFT`]: the node's schema,
/// put in at that position, is read by 2020-12, and this build does not ask which draft another
/// text names.
fn drafted(findings: &mut Findings, at: &Pointer, schema: &Map<String, Value>) {
    schemas::positions(schema, at, &mut |position, at| {
        if position.get("$schema").is_some_and(|named| *named != DRAFT) {
            let message = format!(
                "This build does not check a port's schema that leaves a position to the node and \
                 whose \"$schema\" is not {}, by which the node's schema is read.",
                Value::from(DRAFT)
            );
            findings.add(at.key("$schema"), Rule::NotChecked, message);
        }
    });
}

/// Judges an effect's `failures`, at `at`: each by an error type that the engine does not make
/// and that opens with the kind's `namespace`, where it was read, with a description and the schema of an object's details,
/// which the validator reads, as `read.rs` reads a schema (manifest §7, 11; errors §2, §4).
/// Returns each failure's details that the validator read, by error type.
fn failures(
    findings: &mut Findings,
    at: &Pointer,
    failures: &Value,
    namespace: Option<&str>,
) -> BTreeMap<ErrorType, Schema> {
    let mut read_details = BTreeMap::new();
    let Some(failures) = failures.as_object() else {
        let message = "\"failures\" is an object of failures by their error types, and this value \
                       is not one.";
        findings.add(at.clone(), Rule::WrongForm, message.to_owned());
        return read_details;
    };
    for (error_type, failure) in failures {
        let at = at.key(error_type);
        let written = ErrorType::written(error_type);
        if written.is_none() {
            let message = "This is not an error type, which is two or more parts joined by dots, \
                           each a lower-case letter and then lower-case letters, digits and `_`.";
            findings.add(at.clone(), Rule::NotAName, message.to_owned());
        } else if written.as_ref().and_then(EngineErrorType::of).is_some() {
            let message = "The engine makes this error type, and a kind's failures are its own \
                           code's alone.";
            findings.add(at.clone(), Rule::ErrorTypeNotOwn, message.to_owned());
        } else if let Some(namespace) = namespace
            && !written.is_some_and(|written| written.opens_with(namespace))
        {
            let quoted = Value::from(namespace);
            let message = format!(
                "A kind's own error type opens with its namespace, {quoted}, and this one does not."
            );
            findings.add(at.clone(), Rule::ErrorTypeNotOwn, message);
        }
        let Ok(failure) = findings.object(&at, failure, Object::Failure, &FAILURE) else {
            continue;
        };
        if let Ok(description) = findings.required(&at, failure, Object::Failure, "description") {
            findings.text(&at.key("description"), description).ok();
        }
        let details = failure.get("details");
        let details = details.and_then(|details| findings.schema(&at.key("details"), details).ok());
        let details =
            details.filter(|details| !schemas::unread(findings, &at.key("details"), details));
        if details
            .as_ref()
            .is_some_and(|details| !schemas::object(details))
        {
            let message = "An error's details are an object, and this schema's \"type\" does not \
                           say \"object\".";
            findings.add(at.key("details"), Rule::SchemaNotTaken, message.to_owned());
        }
        let at = at.key("details");
        if let Some(details) = details.filter(|_| !findings.within(&at))
            && let Ok(details) = read::schema(findings, &at, &details, Reading::Details(error_type))
        {
            read_details.insert(ErrorType(error_type.clone()), details);
        }
    }
    read_details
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
