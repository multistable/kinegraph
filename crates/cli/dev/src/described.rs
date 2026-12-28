// SPDX-License-Identifier: Apache-2.0
//! `dev`'s description (command line §7): it writes, stays, and states `untrusted`, since its events carry what the workers' programs write (command line §11); it asks no server and states no permission, since the calls that it makes are of the server that it starts (command line §6). Its events are `ready`, `heartbeat`, its own six and `end` (project §5); its reasons, those of its settings, its folder, the project file, its store and where it listens, those of `kinds lock`, of `check` and of the calls that it makes of its server, and that of a runner that ends by itself.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use cli_runtime::{Expected, member_of, path_judged};
use output::{
    Asks, Effect, EventName, Lasting, Leaf as Fields, LeafError, PROGRAM, ProgramReason, Reason,
};
use serde_json::{Map, Value, json};

/// The leaf's path.
pub const PATH: &str = "dev";

/// The program's own reasons that `dev` meets.
const MEETS: [ProgramReason; 17] = [
    ProgramReason::UnknownOption,
    ProgramReason::InvalidVariable,
    ProgramReason::InvalidArgument,
    ProgramReason::SettingsRefused,
    ProgramReason::NoFile,
    ProgramReason::ReadRefused,
    ProgramReason::FileUnreadable,
    ProgramReason::ProjectRefused,
    ProgramReason::StoreRefused,
    ProgramReason::StoreUnreachable,
    ProgramReason::ListenRefused,
    ProgramReason::ManifestsNotGiven,
    ProgramReason::WriteRefused,
    ProgramReason::DocumentRefused,
    ProgramReason::ServerUnreachable,
    ProgramReason::ReplyUnread,
    ProgramReason::RunnerRefused,
];

/// The reasons of the server that `dev`'s calls of its plan and its deployment may answer, as the development identity, which every request is: those of any call that a body or the server's own state gives, then the deployment's (API §3, §7.2).
const ANSWERED: [Reason; 5] = [
    Reason::TooLarge,
    Reason::Malformed,
    Reason::Unavailable,
    Reason::InternalError,
    Reason::DeploymentRefused,
];

/// Returns what `dev`'s description is made from, with `options`, the options of the settings that it takes as `serve` takes them, `--config` first (project §5).
#[must_use]
pub fn described(options: &[&str]) -> Fields {
    let mut properties = Map::from_iter([(
        "folder".to_owned(),
        json!({"type": "string", "minLength": 1, "description": "The project's folder. Given none, the folder in which the program was started."}),
    )]);
    let mut written = String::new();
    for option in options {
        let member = member_of(option);
        let _ = write!(written, " [{option} <{}>]", template_word(option, &member));
        properties.insert(member, json!({"type": "string"}));
    }
    let parameters =
        json!({"type": "object", "properties": properties, "additionalProperties": false});
    let events = BTreeSet::from(EventName::ALL);
    let errors = (MEETS.into_iter().map(LeafError::Program))
        .chain(ANSWERED.into_iter().map(LeafError::Server));
    Fields {
        path: PATH.to_owned(),
        description: "Serve a project on this machine, write `ready` once the folder is deployed and its workers' programs are started, and bring the server to what the folder states when a file of it changes.".to_owned(),
        template: format!("{PROGRAM} {PATH} [<folder>]{written}"),
        parameters: parameters.as_object().cloned().unwrap_or_default(),
        examples: vec![format!("{PROGRAM} {PATH}"), format!("{PROGRAM} {PATH} refunds")],
        effect: Effect::Write,
        untrusted: true,
        asks: Asks::NoServer,
        lasting: Lasting::Stays { events },
        errors: errors.collect(),
    }
}

/// Returns the word that the template writes for the value of `option`, whose member is `member`: `file` for `--config`, and its member for each setting's.
fn template_word<'w>(option: &str, member: &'w str) -> &'w str {
    if option == "--config" { "file" } else { member }
}

/// Returns the value of the leaf's argument of `member` that `value` gives, as the reader judges it: the folder as it is written, where it is not empty, and every option of the settings as it is written, which the settings judge.
///
/// # Errors
///
/// What a path is to be, where the folder is empty.
pub fn form(member: &str, value: &str) -> Result<Value, Expected> {
    if member == "folder" {
        return path_judged(value);
    }
    Ok(Value::String(value.to_owned()))
}
