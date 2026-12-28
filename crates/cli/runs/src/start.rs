// SPDX-License-Identifier: Apache-2.0
//! `runs start <workflow>`: the call `start` (API §7.1, starts §4), by the workflow's name, with the event, the key, the labels and the trigger that its options give, and the reply, the start's verdict and the run's id, as its result.
//!
//! `--event` and `--labels` each take an object, as JSON text, `@<path>` or `@-` (command line §8); `--key` makes the start one that is made again as itself (starts §3), so that an invocation made again starts no second run (command line §6).

use std::num::NonZeroU32;

use access::Permission;
use cli_client::{Client, Files, Met, Object, Passed, reply_unread};
use cli_runtime::{Expected, shell_word};
use output::{
    Asks, Context, Effect, Lasting, Leaf as Fields, NextAction, PROGRAM, ProgramReason, Reason,
    ResultSchema,
};
use runs::StartReply;
use serde_json::{Map, Value, json};

use cli_client::{ASKED, parameters, template};

use crate::text;

/// The leaf's path.
pub(crate) const PATH: &str = "runs start";

/// How long the leaf may take, in whole seconds: one call, and its reply waited for 60 seconds.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(90) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns what the leaf's description is made from.
pub(crate) fn described() -> Fields {
    let object = "An object: its JSON text, `@` and the path of a file that holds it, or `@-` to read it from standard input.";
    let properties = json!({
        "workflow": {"type": "string", "description": "The name of the workflow to start, deployed in the space."},
        "event": {"type": "string", "description": format!("The event that the run starts from. {object}")},
        "key": {"type": "string", "description": "The start's key: a start made again with it starts no second run (starts §3)."},
        "labels": {"type": "string", "description": format!("The run's labels, each a text by its name. {object}")},
        "trigger": {"type": "string", "description": "The id of the trigger to start from, where the workflow has more than one."},
    });
    Fields {
        path: PATH.to_owned(),
        description:
            "Start a run of a workflow in the space, by the workflow's name, and give the run's id."
                .to_owned(),
        template: template(
            PATH,
            "<workflow> [--event <event>] [--key <key>] [--labels <labels>] [--trigger <trigger>]",
        ),
        parameters: parameters(properties, &["workflow"]),
        examples: vec![
            format!("{PROGRAM} {PATH} refunds{ASKED}"),
            format!(
                "{PROGRAM} {PATH} refunds --event '{{\"name\":\"Ada\"}}' --key greet-ada{ASKED}"
            ),
            format!("{PROGRAM} {PATH} refunds --event @refunds/event.json{ASKED}"),
        ],
        effect: Effect::Write,
        untrusted: false,
        asks: Asks::Server {
            permissions: vec![Permission::Start],
        },
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<StartReply>(),
            timeout_seconds: TIMEOUT,
        },
        errors: cli_client::reasons(
            &[
                ProgramReason::NoFile,
                ProgramReason::ReadRefused,
                ProgramReason::FileUnreadable,
            ],
            &[Reason::StartRefused],
        ),
    }
}

/// What an option that names standard input is to be, where an option before it named it.
const INPUT_ONCE: &str =
    "a JSON object or the path of a file, since standard input, `@-`, is given to one option alone";

/// Returns the value of the leaf's argument of `member` that `value` gives, as the reader judges it: `--event` and `--labels` each an object's JSON text or an `@` form, `@-` where no option before it named standard input, which `input` says and is set by; and any other as it is written.
///
/// # Errors
///
/// What an option that takes an object is to be, where `value` is neither, or names standard input a second time.
pub(crate) fn judged(member: &str, value: &str, input: &mut bool) -> Result<Value, Expected> {
    match member {
        "event" | "labels" if value == "@-" => {
            if *input {
                return Err(Expected(INPUT_ONCE.to_owned()));
            }
            *input = true;
            Ok(Value::String(value.to_owned()))
        }
        "event" | "labels" => Object::form(value),
        _ => Ok(Value::String(value.to_owned())),
    }
}

/// Returns what the leaf passes back when it runs with `words`, its arguments but `--server` and `--space`, through `client`, with the caller's `files`, from which the objects that `--event` and `--labels` name are read: the reply, whole and as it is cut, and the next actions that wait for the run that it names to end and read it, in that order; or what it met.
///
/// # Errors
///
/// What reading an object or the call met, and `reply_unread` of a reply that names no run.
pub(crate) async fn ran(
    words: &Map<String, Value>,
    client: &Client,
    files: &mut Files<'_>,
) -> Result<Passed, Box<Met>> {
    let program = |refusal| Box::new(Met::Program(refusal));
    let mut body = Map::new();
    for (member, value) in words {
        let value = if member == "event" || member == "labels" {
            let object = Object::of(member, text(value)).map_err(program)?;
            Value::Object(object.read(member, files).await.map_err(program)?)
        } else {
            value.clone()
        };
        body.insert(member.clone(), value);
    }
    let reply = client.call(Context::Runs, "start", &body, 0).await?;
    let Some(run) = reply.get("run").and_then(Value::as_str) else {
        return Err(reply_unread(Some(200)));
    };
    let run = shell_word(run);
    let wait = NextAction {
        command: format!("{PROGRAM} runs wait {run}{}", client.asking()),
        description: "Wait for the run to end, and give its whole record.".to_owned(),
    };
    let read = NextAction {
        command: format!("{PROGRAM} runs read {run}{}", client.asking()),
        description: "Read the run's record.".to_owned(),
    };
    let result = Value::Object(reply);
    Ok(Passed {
        cut: result.clone(),
        result,
        next_actions: vec![wait, read],
    })
}
