// SPDX-License-Identifier: Apache-2.0
//! The schema of the line, from which `contracts/schemas/line.v1.json` is written (command line §2).
//!
//! It states the fields, the two forms of a line, a result and a refusal, of which a line is exactly one, and for each reason that this build knows, the code, who answers it and the details that go with it. A reason that the schema does not know is still a refusal, which a reader takes by its code (command line §3), so the schema names no reason as the only ones. The file is written with every object open, since a reader reads past a field that it does not know (see `generated`). The events of a leaf that stays are not stated here.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde_json::{Value, json};

use crate::line::asked::{NextAction, ServerAsked, SpaceAsked};
use crate::line::details::{
    CredentialUnusable, DocumentRefused, FileRefused, FileUnreadable, InvalidArgument,
    InvalidVariable, InvalidWord, LeafTimedOut, ListenRefused, NoFile, NotPassed, ReplyUnread,
    ScenarioRefused, ServerUnreachable, ServerUnverified, SettingsRefused, UnchangedRetry,
    Unconfirmed, UnknownLeaf, UnknownOption,
};
use crate::problem::{REASON_PATTERN, details as problem_details};
use crate::{Answers, Code, Line, ProgramReason, Reason, StoreRefused, StoreUnreachable};

impl JsonSchema for Line {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Line")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "description": "The one JSON object that the program prints for an invocation (command line §2): a result, where `ok` is `true`, or a refusal, where it is `false`.",
            "properties": {
                "format_version": {"const": Line::FORMAT_VERSION, "description": "The line's version."},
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
struct LineErrorSchema;

impl JsonSchema for LineErrorSchema {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("LineError")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut known: Vec<Value> = ProgramReason::ALL
            .into_iter()
            .map(|reason| {
                let details = program_details(reason, generator)
                    .map_or_else(|| json!({"type": "object"}), Schema::to_value);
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
                "attempts": {"type": "integer", "minimum": 1, "description": "How many times the session has met this reason for the same invocation, this one among them."},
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

/// Returns the schema of the details of one of the program's reasons, or none for the one of which no refusal can be made yet: `not_ready`, whose checks come with `doctor`.
fn program_details(reason: ProgramReason, generator: &mut SchemaGenerator) -> Option<Schema> {
    match reason {
        ProgramReason::InvalidWord => Some(generator.subschema_for::<InvalidWord>()),
        ProgramReason::UnknownLeaf => Some(generator.subschema_for::<UnknownLeaf>()),
        ProgramReason::UnknownOption => Some(generator.subschema_for::<UnknownOption>()),
        ProgramReason::InvalidVariable => Some(generator.subschema_for::<InvalidVariable>()),
        ProgramReason::InvalidArgument => Some(generator.subschema_for::<InvalidArgument>()),
        ProgramReason::Unconfirmed => Some(generator.subschema_for::<Unconfirmed>()),
        ProgramReason::NoSpace => Some(json_schema!({"type": "object"})),
        ProgramReason::CredentialUnusable => Some(generator.subschema_for::<CredentialUnusable>()),
        ProgramReason::NoFile => Some(generator.subschema_for::<NoFile>()),
        ProgramReason::ReadRefused | ProgramReason::WriteRefused => {
            Some(generator.subschema_for::<FileRefused>())
        }
        ProgramReason::FileUnreadable => Some(generator.subschema_for::<FileUnreadable>()),
        ProgramReason::SettingsRefused => Some(generator.subschema_for::<SettingsRefused>()),
        ProgramReason::StoreRefused => Some(generator.subschema_for::<StoreRefused>()),
        ProgramReason::StoreUnreachable => Some(generator.subschema_for::<StoreUnreachable>()),
        ProgramReason::ListenRefused => Some(generator.subschema_for::<ListenRefused>()),
        ProgramReason::ServerUnreachable => Some(generator.subschema_for::<ServerUnreachable>()),
        ProgramReason::ServerUnverified => Some(generator.subschema_for::<ServerUnverified>()),
        ProgramReason::LeafTimedOut => Some(generator.subschema_for::<LeafTimedOut>()),
        ProgramReason::UnchangedRetry => Some(generator.subschema_for::<UnchangedRetry>()),
        ProgramReason::ReplyUnread => Some(generator.subschema_for::<ReplyUnread>()),
        ProgramReason::DocumentRefused => Some(generator.subschema_for::<DocumentRefused>()),
        ProgramReason::ScenarioRefused => Some(generator.subschema_for::<ScenarioRefused>()),
        ProgramReason::NotPassed => Some(generator.subschema_for::<NotPassed>()),
        ProgramReason::NotReady => None,
    }
}
