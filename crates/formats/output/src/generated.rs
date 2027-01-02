// SPDX-License-Identifier: Apache-2.0
//! The committed files that are written from the types of the published language.
//!
//! Other languages read these files and never the Rust source, so a committed file that differs from its type would tell them something false. Writing and checking share one answer, [`Generated::stale`]: the example `schemas` writes the files, and CI and the tests ask whether one is stale.
//!
//! [`scenario_schema`] gives the schema from which `contracts/schemas/scenario.v1.json` is written, so that whatever holds a scenario to its schema (scenario §6) holds it to exactly what the file states. The schemas of runs' calls `start`, `read` and `message`, of the worker's three calls, and of releases' calls `deploy`, `plan` and `deployment`, are given so in `calls`, from `replies`.

mod calls;
pub(crate) mod most;

use calls::{
    DEPLOY_SENT, DEPLOYMENT_SENT, DeployCall, DeploymentCall, MessageCall, PLAN_SENT, PlanCall,
    ReadCall, StartCall, WORKER_SENT, WorkerCalls,
};
pub use calls::{
    deploy_schema, deployment_schema, message_schema, plan_schema, read_schema, start_schema,
    worker_schema,
};

use std::borrow::Cow;

use access::Whoami;
use graphs::{Document, LockFile, Manifest, Rule};
use rehearsals::{Rehearsed, Scenario, ScenarioRefusal};
use runs::record;
use schemars::transform::RecursiveTransform;
use schemars::{JsonSchema, Schema, SchemaGenerator, generate::SchemaSettings, json_schema};
use serde_json::{Map, Value, json};

use crate::open::opened;
use crate::{
    Checked, Converted, DeployResult, DeploymentResult, Described, LeafDescription, Line,
    ListedKinds, Listing, LockedKinds, Migrated, NoneFailed, PlanResult, Problem, Program,
    ReadResult, Reasons, RuleItem, ShownKind, Tested, Version, WrittenProject,
};

/// A file that is written from a type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generated {
    /// Where the file stands, from the repository's root.
    pub path: &'static str,
    /// What it holds, as the type stands now.
    pub text: String,
}

impl Generated {
    /// Returns whether the `committed` text, or none where the file does not exist, is not what the type says now.
    #[must_use]
    pub fn stale(&self, committed: Option<&str>) -> bool {
        committed != Some(self.text.as_str())
    }
}

/// Returns every file that is written from the types of the published language: this crate's, and those of each context's crate in `crates/formats`. Each is a schema, in the order of their paths, but the last two: the reasons themselves, as the server answers them, and the rules of the check's findings, each with its title, its fix and its example. Each file of `replies`, which holds what a server or the program writes, a reply, a line or an event, is written opened. The others are written as their types give them: the files that an author keeps.
///
/// One file, the worker's, states one type in two forms. A violation as a worker's library writes it is `Violation`, kept as its type gives it with the rest of what a worker sends; as a worker reads it in what `settle` answers, it is `ViolationRead`, in which a reader reads past a member that it does not know.
#[must_use]
pub fn generated() -> Vec<Generated> {
    let opened = replies().into_iter().map(|reply| Generated {
        path: reply.path,
        text: opened(&reply.schema, reply.sent),
    });
    let mut files: Vec<Generated> = opened
        .chain([
            Generated {
                path: "contracts/schemas/document.v1.json",
                text: schema::<Document>(),
            },
            Generated {
                path: "contracts/schemas/manifest.v1.json",
                text: schema::<Manifest>(),
            },
            Generated {
                path: "contracts/schemas/lock.v1.json",
                text: schema::<LockFile>(),
            },
            Generated {
                path: "contracts/schemas/scenario.v1.json",
                text: written(&scenario_schema()),
            },
        ])
        .collect();
    files.sort_by_key(|file| file.path);
    files.extend([
        Generated {
            path: "contracts/reasons.json",
            text: format!("{:#}\n", json!(Reasons::all())),
        },
        Generated {
            path: "contracts/rules.json",
            text: format!("{:#}\n", rules()),
        },
    ]);
    files
}

/// The schema of a reply, a line or an event, as its types give it, before it is opened.
pub(crate) struct Reply {
    /// Where its file stands, from the repository's root.
    pub(crate) path: &'static str,
    /// The schema that its types give, with what no object refuses taken out where its file is a protocol's.
    pub(crate) schema: String,
    /// The definitions of what a client sends, beside the reply in its file, which stay as they are.
    pub(crate) sent: &'static [&'static str],
}

/// Returns the schema of a call, or of the calls, that `T` states, whose file stands at `path`: what a server replies, read past, beside the definitions that `sent` names, of what a client sends.
fn call<T: JsonSchema>(path: &'static str, sent: &'static [&'static str]) -> Reply {
    Reply {
        path,
        schema: read_past(&schema::<T>(), sent),
        sent,
    }
}

/// Returns the schema of each reply, line and event that a file states, before it is opened: each holds what a server or the program writes, which a later build may add a word to (versions §2).
pub(crate) fn replies() -> Vec<Reply> {
    let reply = |path, schema, sent| Reply { path, schema, sent };
    vec![
        call::<DeployCall>("contracts/schemas/deploy.v1.json", DEPLOY_SENT),
        call::<DeploymentCall>("contracts/schemas/deployment.v1.json", DEPLOYMENT_SENT),
        reply(
            "contracts/schemas/describe.v1.json",
            schema::<Program>(),
            &[],
        ),
        reply(
            "contracts/schemas/doctor.v1.json",
            read_past(&schema::<NoneFailed>(), &[]),
            &[],
        ),
        reply(
            "contracts/schemas/leaf.v1.json",
            read_past(&schema::<LeafParts>(), LEAF_TOLD_APART),
            &[],
        ),
        reply(
            "contracts/schemas/line.v1.json",
            read_past(&schema::<Line>(), &[]),
            &[],
        ),
        call::<MessageCall>("contracts/schemas/message.v1.json", &["MessageBody"]),
        call::<PlanCall>("contracts/schemas/plan.v1.json", PLAN_SENT),
        reply(
            "contracts/schemas/problem.v1.json",
            read_past(&schema::<Problem>(), &[]),
            &[],
        ),
        reply(
            "contracts/schemas/reasons.v1.json",
            schema::<Reasons>(),
            &[],
        ),
        call::<ReadCall>("contracts/schemas/read.v1.json", &["Read"]),
        reply(
            "contracts/schemas/record.v1.json",
            read_past(&schema::<RecordParts>(), &[]),
            &[],
        ),
        reply(
            "contracts/schemas/rehearsal.v1.json",
            read_past(&schema::<Rehearsal>(), &[]),
            &[],
        ),
        reply(
            "contracts/schemas/results.v1.json",
            read_past(&schema::<Results>(), RESULTS_TOLD_APART),
            &[],
        ),
        call::<StartCall>("contracts/schemas/start.v1.json", &["Start"]),
        reply("contracts/schemas/whoami.v1.json", schema::<Whoami>(), &[]),
        call::<WorkerCalls>("contracts/schemas/worker.v1.json", WORKER_SENT),
    ]
}

/// The definitions of the leaf's file whose refusals tell their cases apart, which stay as they are: what `describe` gives, told apart by which of `program`, `leaf` and `senses` it holds; a sense, by the one member that it holds; and a reason of the program's own, which holds no `status`, as a reason of the API's does (command line §7).
const LEAF_TOLD_APART: &[&str] = &["Described", "Sense", "ProgramReasonItem"];

/// The definition of the results' file whose refusals tell its cases apart, which stays as it is: the listing, told apart by its one key, `groups` or `leaves`, whose later case is an object of one member of another name (command line §7).
const RESULTS_TOLD_APART: &[&str] = &["Listing"];

/// Returns the rules of the check's findings (types §3), under `items`, each a [`RuleItem`] in the order of [`Rule::ALL`]: its name, `rule`, its `title`, its `fix` and its `example`, as the format holds them. An example that is not JSON is null, which the format's tests refuse.
fn rules() -> Value {
    let items: Vec<RuleItem> = Rule::ALL.iter().copied().map(RuleItem::from).collect();
    json!({ "items": items })
}

/// A leaf's description, which one file states, with what `describe` gives under `$defs`: the program, one leaf, or a name's senses (command line §7).
struct LeafParts;

impl JsonSchema for LeafParts {
    fn schema_name() -> Cow<'static, str> {
        "LeafParts".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let leaf = json_schema!({
            "description": "A leaf's description, as `kinegraph describe <path>` gives it under `leaf` (command line §7). Under `$defs`, `Described` is what `describe` gives: the program under `program`; one leaf under `leaf`, with `senses` beside it where its words have any; or a name's senses alone under `senses`.",
            "allOf": [generator.subschema_for::<LeafDescription>()],
        });
        // Stated under `$defs` alone: what `describe` gives is no leaf's description, so the root does not take it.
        let _ = generator.subschema_for::<Described>();
        leaf
    }
}

/// The results of the program's own leaves that no other file states, each under `$defs`, where a reader takes the one that it reads.
struct Results;

impl JsonSchema for Results {
    fn schema_name() -> Cow<'static, str> {
        "Results".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The results of the program's own leaves that no other file states, each under `$defs`: `Version`, what `kinegraph --version` gives (command line §5); `Listing`, what the program lists where it is given no word but `--human` or `--verbose`, or the first words of paths (command line §7); `Checked`, what `check` gives (command line §8); `Tested`, what `test` gives (command line §8); `Migrated`, what `migrate` gives (versions §3); `ReadResult`, what `runs read` and `runs wait` give, the reply of `read` whole or the record cut to what fits a line (command line §8, §10); `LockedKinds`, `ListedKinds` and `ShownKind`, what `kinds lock`, `kinds list` and `kinds show` give (project §4); `PlanResult`, `DeployResult` and `DeploymentResult`, what `releases plan`, `releases deploy` and `releases deployment` give, the reply of their call whole or cut to what fits a line (command line §8, §10); `WrittenProject`, what `init` gives (project §3); and `Converted`, what `convert` gives (converting §2). A result is judged by the definition of its own; any of them passes this one.",
            "anyOf": [
                generator.subschema_for::<Version>(),
                generator.subschema_for::<Listing>(),
                generator.subschema_for::<Checked>(),
                generator.subschema_for::<Tested>(),
                generator.subschema_for::<Migrated>(),
                generator.subschema_for::<ReadResult>(),
                generator.subschema_for::<LockedKinds>(),
                generator.subschema_for::<ListedKinds>(),
                generator.subschema_for::<ShownKind>(),
                generator.subschema_for::<PlanResult>(),
                generator.subschema_for::<DeployResult>(),
                generator.subschema_for::<DeploymentResult>(),
                generator.subschema_for::<WrittenProject>(),
                generator.subschema_for::<Converted>(),
            ],
        })
    }
}

/// The parts of a run's record, which one file states: the run's own fields, a firing, a token and a message (record §2, §7), each under `$defs`, where a reader takes the one that it reads.
struct RecordParts;

impl JsonSchema for RecordParts {
    fn schema_name() -> Cow<'static, str> {
        "RecordParts".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The parts of a run's record (record §2, §7): the run's own fields, a firing, a token and a message, each under `$defs`. A part is judged by the definition of its own; any of them passes this one. Of the cases that the pages name (foundations §2.3; record §2.6, §3; machine §4; versions §2), this file states those that a record holds so far; each other is added with what first writes it (API §9).",
            "anyOf": [
                generator.subschema_for::<record::Run>(),
                generator.subschema_for::<record::Firing>(),
                generator.subschema_for::<record::Token>(),
                generator.subschema_for::<record::Message>(),
            ],
        })
    }
}

/// What a rehearsal gives, and the refusal of a scenario, which one file states (scenario §6), each under `$defs`, where a reader takes the one that it reads.
struct Rehearsal;

impl JsonSchema for Rehearsal {
    fn schema_name() -> Cow<'static, str> {
        "Rehearsal".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "What a rehearsal gives, and the refusal of a scenario that does not fit its document (scenario §6), each under `$defs`. What a rehearsal gives is judged by the definition `Rehearsed`, and a refusal by `ScenarioRefusal`; either passes this one. Of the cases that the page names, this file states those that a rehearsal gives so far; each other is added with what first gives it (scenario §6).",
            "anyOf": [
                generator.subschema_for::<Rehearsed>(),
                generator.subschema_for::<ScenarioRefusal>(),
            ],
        })
    }
}

/// Returns the schema of a scenario (scenario §1 to §3, §5), as JSON: the one from which `contracts/schemas/scenario.v1.json` is written, so that whatever holds a scenario to its schema holds it to exactly what the file states.
///
/// # Examples
///
/// ```
/// use kinegraph_output::scenario_schema;
///
/// let schema = scenario_schema();
/// assert_eq!(schema["additionalProperties"], false);
/// assert_eq!(schema["required"], serde_json::json!(["scenario", "name", "document"]));
/// ```
#[must_use]
pub fn scenario_schema() -> Value {
    tightened::<Scenario>()
}

/// Returns the JSON Schema of `T`, of the 2020-12 draft, as a file holds it.
fn schema<T: JsonSchema>() -> String {
    written(&tightened::<T>())
}

/// Returns the JSON Schema of `T`, of the 2020-12 draft, as JSON, with what no published format means removed ([`tighten`]).
fn tightened<T: JsonSchema>() -> Value {
    SchemaSettings::draft2020_12()
        .with_transform(RecursiveTransform(tighten))
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value()
}

/// Returns `schema` written as a file holds it: indented, and ended by a line feed.
fn written(schema: &Value) -> String {
    format!("{schema:#}\n")
}

/// Returns the schema `text` of a protocol's file with no member stated as refused, whatever type stated it, but in the definitions under `$defs` that `leaves` names: no object refuses a member that it does not know, and no object states a member `false`. A reader of a record or of a problem reads past a member that it does not know (API §1, §9), and so does a reader of what a rehearsal gives (scenario §6), of the line, and of `doctor`'s result, a leaf's description and the results of the program's own leaves, which the line carries (command line §3 item 2); a protocol changes by adding alone (versions §2), so a member that one case of this build refuses may be one that a later build adds to it. Each of the files says so of every object in it, and this is the one place that says it. A `oneOf` whose cases stated a member `false` is then an `anyOf`, since a value of one case may now pass another, and is judged by the case that it is. A file that states a call's body beside its reply leaves the body's definition, since the server refuses a member that the call does not take (API §1), and a reply's objects, which a client reads, are read past as every other. A sum whose cases are told apart by what each refuses leaves its definitions too, and so does a case of one that refuses what tells it apart, since a reader that read past those members could not tell the cases apart. A body that comes to hold an object of its own names that definition in `leaves` too, or its refusals are taken out with the rest. An object whose keys a pattern states, such as a map by JSON Pointer, keeps its refusal: its keys are what it holds, not the members of a type that a later edition may add to, so a key that its pattern does not take is no member read past.
fn read_past(text: &str, leaves: &[&str]) -> String {
    let Ok(mut schema) = serde_json::from_str::<Value>(text) else {
        return text.to_owned();
    };
    let mut objects = vec![&mut schema];
    while let Some(value) = objects.pop() {
        match value {
            Value::Object(object) => {
                let keyed_by_pattern = object.contains_key("patternProperties");
                for keyword in ["additionalProperties", "unevaluatedProperties"] {
                    if !keyed_by_pattern && object.get(keyword) == Some(&Value::Bool(false)) {
                        object.remove(keyword);
                    }
                }
                take_members(object);
                for (keyword, member) in object.iter_mut() {
                    match (keyword.as_str(), member) {
                        ("$defs", Value::Object(definitions)) => objects.extend(
                            (definitions.iter_mut())
                                .filter(|(name, _)| !leaves.contains(&name.as_str()))
                                .map(|(_, definition)| definition),
                        ),
                        (_, member) => objects.push(member),
                    }
                }
            }
            Value::Array(items) => objects.extend(items.iter_mut()),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    format!("{schema:#}\n")
}

/// Takes from `object` each member that it states `false`; where its `oneOf` has a case that stated one, the cases become an `anyOf`, since a value of a case may now pass another.
fn take_members(object: &mut Map<String, Value>) {
    let refused = |case: &Value| {
        (case.get("properties").and_then(Value::as_object))
            .is_some_and(|members| members.values().any(|member| *member == false))
    };
    let any = (object.get("oneOf").and_then(Value::as_array))
        .is_some_and(|cases| cases.iter().any(refused));
    if any && let Some(cases) = object.remove("oneOf") {
        object.insert("anyOf".to_owned(), cases);
    }
    if let Some(Value::Object(members)) = object.get_mut("properties") {
        members.retain(|_, member| *member != false);
    }
}

/// Removes from one schema what no published format means.
///
/// The `null` that schemars adds to a field that may be left out goes (schemars adds it to such a field alone, so every property is tightened): the pages give such a field no `null`, and the check refuses a value of a form that its page does not give (document §7 and manifest §7, item 1). A field that holds a value (document §4), such as a message edge's `payload` or a document's `output`, keeps `null` as one of its literals, since the definition of a value states it, and no property does. And `format` goes, since the engine never asserts it (types §2.1), and a reader in another language would take it for a promise; the most that it says of a number is stated in its place, as [`most::state_most`] does, since every published number but a value has one (types §2.6).
fn tighten(schema: &mut Schema) {
    let Some(object) = schema.as_object_mut() else {
        return;
    };
    most::state_most(object);
    if let Some(Value::Object(properties)) = object.get_mut("properties") {
        for property in properties.values_mut() {
            if let Value::Object(property) = property {
                drop_null(property);
            }
        }
    }
}

/// Takes `null` out of the schema of a field that may be left out, in the two forms in which a schema says "or null".
fn drop_null(property: &mut Map<String, Value>) {
    if let Some(Value::Array(types)) = property.get_mut("type") {
        types.retain(|name| name != "null");
        if let [only] = types.as_slice() {
            let only = only.clone();
            property.insert("type".to_owned(), only);
        }
    }
    let null = json!({"type": "null"});
    let Some(Value::Array(any_of)) = property.get("anyOf") else {
        return;
    };
    let kept: Vec<Value> = any_of.iter().filter(|one| **one != null).cloned().collect();
    if let [Value::Object(only)] = kept.as_slice() {
        let only = only.clone();
        property.remove("anyOf");
        for (keyword, value) in only {
            property.entry(keyword).or_insert(value);
        }
    } else {
        property.insert("anyOf".to_owned(), Value::Array(kept));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::drop_null;

    /// A field's `anyOf` that holds two forms or more beside `null` loses `null` alone, and keeps the others as an `anyOf`.
    ///
    /// Scenario: the schema of a field that may be a text, an integer or null, written as an `anyOf`, has its `null` taken out.
    ///
    /// Expected behavior:
    /// - the schema is an `anyOf` of the text and the integer, in that order, and nothing else.
    #[test]
    fn an_any_of_of_two_forms_and_null_keeps_the_two() {
        let mut property =
            json!({"anyOf": [{"type": "string"}, {"type": "integer"}, {"type": "null"}]})
                .as_object()
                .cloned()
                .unwrap();

        drop_null(&mut property);

        assert_eq!(
            Value::Object(property),
            json!({"anyOf": [{"type": "string"}, {"type": "integer"}]})
        );
    }
}
