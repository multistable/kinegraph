// SPDX-License-Identifier: Apache-2.0
//! The schema of the line, from which `contracts/schemas/line.v1.json` is written (command line §2).
//!
//! It states the fields, the two forms of a line, a result and a refusal, of which a line is exactly one, and for each reason that this build knows, the code, who answers it and the details that go with it. A reason that the schema does not know is still a refusal, which a reader takes by its code (command line §3), so the schema names no reason as the only ones. The file is written with every object open, since a reader reads past a field that it does not know (see `generated`). Under `$defs` stand the events of a leaf that stays too, as `Event`, which no line is.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde_json::{Value, json};

use crate::line::asked::{NextAction, ServerAsked, SpaceAsked};
use crate::line::details::{
    CredentialUnusable, DocumentRefused, FileRefused, FileUnreadable, InvalidArgument,
    InvalidVariable, InvalidWord, LeafTimedOut, ListenRefused, NoFile, NotConverted, NotPassed,
    ReplyUnread, RunnerRefused, ScenarioRefused, ServerUnreachable, ServerUnverified,
    SettingsRefused, UnchangedRetry, Unconfirmed, UnknownLeaf, UnknownOption,
};
use crate::line::project::{LockStale, ManifestsNotGiven, NoKind, PathTaken, ProjectRefused};
use crate::problem::{REASON_PATTERN, details as problem_details};
use crate::{Answers, Code, Event, Line, NotReady, ProgramReason, Reason, StoreUnreachable};

impl JsonSchema for Line {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Line")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        // Stated under `$defs` alone: an event is no line, so the root does not take one.
        let _ = generator.subschema_for::<Event>();
        json_schema!({
            "type": "object",
            "description": "The one JSON object that the program prints for an invocation (command line §2): a result, where `ok` is `true`, or a refusal, where it is `false`. Its published schema is the contract of a reader of version 1: it takes what a later build of version 1 may add (command line §3).",
            "properties": {
                "format_version": {"const": Line::FORMAT_VERSION, "description": "The line's version, which a reader holds to the plain spelling `1` before it reads any other field (command line §3 item 1): `1.0` passes this schema, since a schema compares numbers by their value."},
                "ok": {"type": "boolean", "description": "Whether the leaf did what it was asked and, where it judges something, found it right."},
                "command": {"type": "string", "description": "The program's name and the path of the leaf that answered, or the words that were read as a path."},
                "args": {"type": "object", "description": "What the leaf ran with, by name."},
                "result": {"description": "What the leaf gives, of the form that its description states; or, where `--out` is given, the file that holds it."},
                "result_cut": {"const": true, "description": "Present where the result is a part of the whole."},
                "untrusted": {"const": true, "description": "Present where the result holds content that a run, a delivery or an upkeep carried."},
                "error": generator.subschema_for::<LineErrorSchema>(),
                "fix": {"type": "string", "description": "What to do next, as an instruction, the same each time for a reason."},
                "server": generator.subschema_for::<ServerAsked>(),
                "space": generator.subschema_for::<SpaceAsked>(),
                "next_actions": {
                    "type": "array",
                    "items": generator.subschema_for::<NextAction>(),
                    "description": "Invocations that may follow, the most useful first.",
                },
            },
            "required": ["format_version", "ok", "command", "next_actions"],
            "oneOf": [
                {
                    "description": "A result.",
                    "properties": {"ok": {"const": true}, "next_actions": {"type": "array"}},
                    "required": ["args", "result"],
                    "not": {"anyOf": [{"required": ["error"]}, {"required": ["fix"]}]},
                },
                {
                    "description": "A refusal, which holds at least one next action.",
                    "properties": {"ok": {"const": false}, "next_actions": {"minItems": 1}},
                    "required": ["error", "fix"],
                    "not": {"anyOf": [{"required": ["result"]}, {"required": ["result_cut"]}, {"required": ["untrusted"]}]},
                },
            ],
        })
    }
}

/// The parts of a refusal's `error`, which the line's schema states under `$defs`.
pub(crate) struct LineErrorSchema;

impl JsonSchema for LineErrorSchema {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("LineError")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut known: Vec<Value> = ProgramReason::ALL
            .into_iter()
            .map(|reason| {
                let details = program_details(reason, generator).to_value();
                stated(reason.name(), reason.code(), reason.answers(), &details)
            })
            .collect();
        known.extend(Reason::ALL.into_iter().map(|reason| {
            let details = problem_details(reason, generator)
                .map_or_else(|| json!({"type": "object"}), Schema::to_value);
            stated(
                reason.name(),
                Code::from(reason.class()),
                reason.answers(),
                &details,
            )
        }));
        json_schema!({
            "type": "object",
            "description": "Why the invocation is refused.",
            "properties": {
                "code": generator.subschema_for::<Code>(),
                "reason": {"type": "string", "pattern": REASON_PATTERN, "description": "The fixed name of why."},
                "answers": generator.subschema_for::<Answers>(),
                "message": {"type": "string", "description": "The reason's sentence, which is the same each time."},
                "details": {"type": "object", "description": "What this refusal says beyond its reason, under the keys that the reason states."},
                "details_cut": {"const": true, "description": "Present where a server's details were cut to the bound of a line."},
                "attempts": {"type": "integer", "format": "uint32", "minimum": 1, "description": "How many times the session has met this reason for the same invocation, this one among them."},
            },
            "required": ["code", "reason", "message", "details"],
            "allOf": known,
        })
    }
}

/// Returns what the schema says of a reason that this build knows: its code, who answers it, and its details.
fn stated(name: &str, code: Code, answers: Answers, details: &Value) -> Value {
    json!({
        "if": {"properties": {"reason": {"const": name}}, "required": ["reason"]},
        "then": {
            "properties": {
                "code": {"const": code.name()},
                "answers": {"const": answers.name()},
                "details": details,
            },
            "required": ["answers"],
        },
    })
}

/// Returns the schema of the details of one of the program's reasons.
fn program_details(reason: ProgramReason, generator: &mut SchemaGenerator) -> Schema {
    match reason {
        ProgramReason::InvalidWord => generator.subschema_for::<InvalidWord>(),
        ProgramReason::UnknownLeaf => generator.subschema_for::<UnknownLeaf>(),
        ProgramReason::UnknownOption => generator.subschema_for::<UnknownOption>(),
        ProgramReason::InvalidVariable => generator.subschema_for::<InvalidVariable>(),
        ProgramReason::InvalidArgument => generator.subschema_for::<InvalidArgument>(),
        ProgramReason::Unconfirmed => generator.subschema_for::<Unconfirmed>(),
        ProgramReason::NoSpace => json_schema!({"type": "object"}),
        ProgramReason::CredentialUnusable => generator.subschema_for::<CredentialUnusable>(),
        ProgramReason::NoFile => generator.subschema_for::<NoFile>(),
        ProgramReason::ReadRefused | ProgramReason::WriteRefused => {
            generator.subschema_for::<FileRefused>()
        }
        ProgramReason::FileUnreadable => generator.subschema_for::<FileUnreadable>(),
        ProgramReason::SettingsRefused => generator.subschema_for::<SettingsRefused>(),
        ProgramReason::StoreRefused => store_refused(),
        ProgramReason::StoreUnreachable => generator.subschema_for::<StoreUnreachable>(),
        ProgramReason::ListenRefused => generator.subschema_for::<ListenRefused>(),
        ProgramReason::RunnerRefused => generator.subschema_for::<RunnerRefused>(),
        ProgramReason::ServerUnreachable => generator.subschema_for::<ServerUnreachable>(),
        ProgramReason::ServerUnverified => generator.subschema_for::<ServerUnverified>(),
        ProgramReason::LeafTimedOut => generator.subschema_for::<LeafTimedOut>(),
        ProgramReason::UnchangedRetry => generator.subschema_for::<UnchangedRetry>(),
        ProgramReason::ReplyUnread => generator.subschema_for::<ReplyUnread>(),
        ProgramReason::DocumentRefused => generator.subschema_for::<DocumentRefused>(),
        ProgramReason::ScenarioRefused => generator.subschema_for::<ScenarioRefused>(),
        ProgramReason::NotPassed => generator.subschema_for::<NotPassed>(),
        ProgramReason::NotReady => generator.subschema_for::<NotReady>(),
        ProgramReason::PathTaken => generator.subschema_for::<PathTaken>(),
        ProgramReason::ProjectRefused => generator.subschema_for::<ProjectRefused>(),
        ProgramReason::ManifestsNotGiven => generator.subschema_for::<ManifestsNotGiven>(),
        ProgramReason::LockStale => generator.subschema_for::<LockStale>(),
        ProgramReason::NoKind => generator.subschema_for::<NoKind>(),
        ProgramReason::NotConverted => generator.subschema_for::<NotConverted>(),
    }
}

/// Returns the schema of `store_refused`'s details from §5's table of `why`: each word that the table names, described by its stage and by where its row says that it is given, each link written as its text, with the keys beside it. The line's schema takes any other word with any keys, as it takes a later word of every set that the page does not call closed.
fn store_refused() -> Schema {
    let text = |description: &str| json!({"type": "string", "description": description});
    let version = |description: &str| json!({"type": "integer", "format": "uint32", "minimum": 0, "description": description});
    let path = text("The file, as the system resolves it.");
    let schema = text("The schema, as the settings name it.");
    let sqlstate = text("The database's own code for its refusal.");
    let case = |why: &str, description: &str, keys: Value, required: &[&str]| {
        let mut properties = json!({"why": {"type": "string", "const": why}});
        if let (Value::Object(properties), Value::Object(keys)) = (&mut properties, keys) {
            properties.extend(keys);
        }
        let mut required = required.to_vec();
        required.insert(0, "why");
        json!({"type": "object", "description": description, "properties": properties, "required": required})
    };
    let either = |mut case: Value, one: &str, other: &str| {
        if let Value::Object(object) = &mut case {
            object.insert(
                "anyOf".to_owned(),
                json!([{"required": [one]}, {"required": [other]}]),
            );
        }
        case
    };
    let cases = json!({
        "description": "The details of `store_refused`: why the store is refused, with the keys beside it (command line §5).",
        "oneOf": [
            case("memory", "Reaching it: `migrate` is asked to move a `memory` store, which it refuses (versions §3).", json!({}), &[]),
            case("not_verified", "Reaching it: a `postgres` database is reached, and the connection to it is not verified (settings §2): the database offers no encryption, the server does not verify its certificate or its name, or the TLS of the connection is refused for another cause.", json!({"host": text("The host, as `store.url` names it.")}), &["host"]),
            either(case("not_a_store", "At any stage: the file that `store.data` names is there, and is not a SQLite database, or is found damaged, or holds for the store's version (versions §3) a number below 0, which no move writes; or the schema that `store.schema` names is there, and holds a table or another relation and no store's version, or for that version what no move writes.", json!({"path": path, "schema": schema}), &[]), "path", "schema"),
            either(case("not_admitted", "At any stage: the store answers and refuses the server for a cause that no other `why` and no reason for now names: a `postgres` database refuses its connection or its use of the store's schema and tables, or the system refuses it the writing of a `sqlite` store's file that is there, or that file does not keep a setting that the server gives its connection and rests on.", json!({"sqlstate": sqlstate, "path": path, "setting": text("The setting that the file does not keep, as SQLite names it.")}), &[]), "sqlstate", "path"),
            case("in_use", "Holding it, or at any stage: another server, or another program, holds the store: it does not give a server whose runner is local sole use, or, at any stage, it holds the store locked against whoever meets it: a `sqlite` file, or a `postgres` store's tables, where the database answers that the lock is not to be had (`sqlstate` `55P03`) or ends a deadlock (`40P01`).", json!({"sqlstate": sqlstate}), &[]),
            case("other_runner", "Holding it: a server finds that the other runner has served the store (local runner §1).", json!({}), &[]),
            either(case("not_made", "Reading it: the store is missing, and the system or the database refuses to make it: the file of a `sqlite` store, or the schema and tables of a `postgres` one.", json!({"path": path, "schema": schema}), &[]), "path", "schema"),
            case("version", "Reading it: the store is at a version that the build does not serve, or a server in production finds none.", json!({"server_version": version("The version of the store that the build is at."), "store_version": version("The store's version, where there is a store.")}), &["server_version"]),
            either(case("not_moved", "Reading it: a move of the store to the next version was begun and was not made, so the store stays at the version before it (versions §3): the database refuses the move, from its first statement to its commit, for what a statement says or for what the store holds, or a row of a table references no row once the move's statements have run. A move that fails for another cause, as on a full disk, is answered as that cause is at any stage: `store_unreachable`, or the `why` that names it.", json!({"server_version": version("The version of the store that the build is at."), "store_version": version("The store's version: the one before the move that was not made."), "said": text("What the database said as it refused, in its words."), "table": text("The table of the row that references no row, as the database names it.")}), &["server_version", "store_version"]), "said", "table"),
        ],
    });
    let Ok(stated) = Schema::try_from(cases) else {
        return json_schema!({"type": "object"});
    };
    stated
}
