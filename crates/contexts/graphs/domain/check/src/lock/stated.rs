// SPDX-License-Identifier: Apache-2.0
//! What a manifest that the check reads whole states whatever its shape (manifest §7): its fields,
//! its description, `config`, the schema of a port, `failures`, `timeout_seconds`, `connection` and
//! `examples`, each judged here once. What its shape alone gives it, the shape's own file judges.

use std::collections::{BTreeMap, BTreeSet};

use graphs::{EngineErrorType, ErrorType, Name, Rule};
use pointer::Pointer;
use serde_json::{Map, Value};

use super::example::{self, Holding};
use super::schemas;
use crate::attempts;
use crate::check::list;
use crate::findings::{Findings, Format, Object};
use crate::forms::takes::{self, Takes, marks};
use crate::read::{self, Reading, Schema};

/// The schemas of a manifest that the check reads whole, each read by the validator once and each
/// where it was read: `config`, the schema of each port, the `details` of each failure that
/// states them, by error type, and the schema of each message; and the fields of `config` that
/// `x-stated-by` names in the schemas of the ports, read in the one walk that judges each. A node's
/// shape takes them from here; none are of a manifest whose schemas are not read.
#[derive(Debug, Clone, Default)]
pub(crate) struct Schemas {
    /// The kind's `config`.
    pub(crate) config: Option<Schema>,
    /// The schema of each port that the manifest states, by the port's name.
    pub(crate) ports: BTreeMap<Name, Schema>,
    /// The `details` of each failure that states them, by error type.
    pub(crate) details: BTreeMap<ErrorType, Schema>,
    /// The schema of each message that a process takes, by the message's name.
    pub(crate) messages: BTreeMap<Name, Schema>,
    /// The fields of `config` that `x-stated-by` names in the schema of a port, each of which
    /// holds a schema on a node (manifest §3).
    pub(crate) stated_by: BTreeSet<String>,
}

/// What a manifest's `ports` were read as.
#[derive(Debug, Default)]
pub(super) struct Ports {
    /// The names of the ports that the kind states, whatever is refused inside each; none where
    /// they were not all read, `ports` being of no form, or `node_ports`, which is not read, giving
    /// a node more of them (manifest §3): then no example is refused for the port that it names.
    pub(super) named: Option<BTreeSet<Name>>,
    /// The schema of each port with its validator, where it was read: none where a finding stands
    /// at or inside it.
    pub(super) schemas: BTreeMap<Name, Schema>,
    /// Each field that an `x-stated-by` in one of the schemas names by a text, whether or not
    /// `config` declares it.
    pub(super) stated_by: BTreeSet<String>,
}

/// A manifest's `config` and where it stands, where its fields were read.
pub(super) type Config<'c> = Option<(&'c Pointer, &'c Map<String, Value>)>;

/// The fields that a failure takes (errors §4).
const FAILURE: [&str; 2] = ["description", "details"];

/// Whether a node of the kind names a connection, by name (providers §3).
const CONNECTION: [(&str, ()); 2] = [("required", ()), ("optional", ())];

/// Judges what the manifest `object` at `at`, which findings name as `what`, states whatever its
/// shape: the fields that it `takes`, and each that is not left to its shape. Its kind's namespace
/// is `namespace`, where its kind was read, and `ports` judges what `ports` holds, where it is
/// stated, as its shape states its ports, against `config`. Returns its schemas that the validator
/// read, with no message's.
pub(super) fn judge(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    (what, takes): (Object, &[&str]),
    namespace: Option<&str>,
    ports: impl FnOnce(&mut Findings, &Pointer, Option<&Value>, Config<'_>) -> Ports,
) -> Schemas {
    findings.takes(at, object, what, takes);
    findings.version(at, object, Format::Manifest(what));
    if let Ok(description) = findings.required(at, object, what, "description") {
        findings.text(&at.key("description"), description).ok();
    }
    let config_at = at.key("config");
    let config = findings.required(at, object, what, "config").ok();
    let config = config.and_then(|config| findings.schema(&config_at, config).ok());
    let read_config = config
        .as_ref()
        .and_then(|config| read::schema(findings, &config_at, config, Reading::Config).ok());
    let config = config.filter(|config| configuration(findings, &config_at, config));
    let stated = findings.required(at, object, what, "ports").ok();
    let config = config.as_ref().map(|config| (&config_at, config));
    let ports = ports(findings, &at.key("ports"), stated, config);
    let details = object
        .get("failures")
        .map_or_else(BTreeMap::new, |failures| {
            self::failures(findings, &at.key("failures"), failures, namespace)
        });
    if let Some(timeout) = object.get("timeout_seconds") {
        attempts::timeout(findings, &at.key("timeout_seconds"), timeout);
    }
    findings.one_of(at, object, "connection", &CONNECTION).ok();
    if let Some(examples) = object.get("examples") {
        let config = (read_config.as_ref())
            .filter(|_| !findings.within(&config_at))
            .map(Schema::validator);
        let holding = Holding::of(config, &ports);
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
        ports: ports.schemas,
        details,
        messages: BTreeMap::new(),
        stated_by: ports.stated_by,
    }
}

/// Adds a finding at each of `fields` that the manifest `object` at `at` holds, each a field that
/// `who`, as a sentence opens with it, holds none of, with why.
pub(super) fn holds_none(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    who: &str,
    fields: &[(&str, &str)],
) {
    for (field, why) in fields {
        if object.contains_key(*field) {
            let quoted = Value::from(*field);
            let message = format!("{who} holds no {quoted}, {why}.");
            findings.add(at.key(field), Rule::FieldNotTaken, message);
        }
    }
}

/// Judges `config`, at `at`: the schema of an exact object, and each `x-takes` in it, which is
/// refused where this build does not read it, as `marks.rs` says, and else judged by what it says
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
    let unread_marks: BTreeMap<_, _> = marks::unread(&Value::Object(config.clone()))
        .into_iter()
        .map(|(mark, message)| {
            let at = mark.steps().fold(at.clone(), |at, step| at.key(&step));
            (at, message)
        })
        .collect();
    for (at, message) in &unread_marks {
        findings.add(at.key("x-takes"), Rule::NotChecked, message.clone());
    }
    schemas::positions(config, at, &mut |position, at| {
        if unread_marks.contains_key(at) {
            return;
        }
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

/// Returns whether `name`, a port's at `at`, is one that no port of a manifest has, whatever its
/// shape and the case of its letters, with a finding that it is (manifest §3, §7, 8).
pub(super) fn reserved(findings: &mut Findings, at: &Pointer, name: &str) -> bool {
    let reserved = (["error", "failed"].iter()).any(|held| name.eq_ignore_ascii_case(held));
    if reserved {
        let quoted = Value::from(name);
        let message = format!(
            "This port is named {quoted}, and no port of a manifest is named \"error\" or \
             \"failed\", the case of letters ignored."
        );
        findings.add(at.clone(), Rule::PortReserved, message);
    }
    reserved
}

impl Ports {
    /// Judges the schema of `port`, the port `name` at `at`, which findings name as `what`, and
    /// each `x-stated-by` in it, alone in its position, against `config` where its fields were
    /// read (manifest §3, §7, 5). Where the schema leaves a position to the node, each `$schema`
    /// in it is the one text of [`DRAFT`]. Keeps the schema with its validator, read once, as
    /// `read.rs` reads a schema, where nothing in it was refused before, whose findings else stand
    /// alone; and each field that an `x-stated-by` in it names: the one walk of the check that
    /// reads them.
    pub(super) fn read(
        &mut self,
        findings: &mut Findings,
        at: &Pointer,
        name: &Name,
        (what, port): (Object, &Map<String, Value>),
        config: Config<'_>,
    ) {
        let schema = findings.required(at, port, what, "schema").ok();
        let at = at.key("schema");
        let schema = schema.and_then(|schema| findings.schema(&at, schema).ok());
        let Some(schema) = schema else {
            return;
        };
        let mut marked = false;
        schemas::positions(&schema, &at, &mut |position, at| {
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
                let message =
                    "\"x-stated-by\" names a field of \"config\", and this value is no text.";
                findings.add(at, Rule::WrongForm, message.to_owned());
                return;
            };
            self.stated_by.insert(name.to_owned());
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
            drafted(findings, &at, &schema);
        }
        if !findings.within(&at)
            && let Ok(schema) = read::schema(findings, &at, &schema, Reading::Port(&name.0))
        {
            self.schemas.insert(name.clone(), schema);
        }
    }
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

/// Judges a kind's `failures`, at `at`: each by an error type that the engine does not make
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
