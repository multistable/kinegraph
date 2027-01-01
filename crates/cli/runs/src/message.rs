// SPDX-License-Identifier: Apache-2.0
//! `runs message <run>`: the call `message` (API §7.1), to a run, with the message's id, the receive that it is for and what it carries, each as its option gives it, and the reply, the verdict with the violation beside `violated`, as its result.
//!
//! A violation holds the schema's own words and the payload's keys, neither of which has a bound. A verdict whose line would be past its bound for one is given in part: the verdict, and of the violation `at` and `expected`, each cut to its first 128 characters, and `found`, with `result_cut`; and the program writes the reply whole to the file that `--out` names, in its place (command line §8, §10). The part passes the schema that the whole does, so `at` is a JSON Pointer in it too.
//!
//! A verdict is an answer and no refusal (API §7.1), so the leaf exits 0 by each of the seven. `--payload` takes any JSON value, as JSON text, `@<path>` or `@-`: a text is given in its quotes. `--id` makes the message one that is sent again as itself: sent again with its id, it is given the first verdict that applies then, `duplicate` where the first was taken and the run has not ended and was not asked to stop, and `run_ended` where it has ended or was asked to stop since (API §8), so that an invocation made again delivers nothing twice (command line §6).

use std::num::NonZeroU32;

use access::Permission;
use cli_client::{
    ANY_VALUE_DESCRIBED, ASKED, AnyValue, Client, Files, Met, Passed, parameters, reply_unread,
    template,
};
use cli_runtime::{Expected, cut, shell_word};
use output::{
    Asks, Context, Effect, Lasting, Leaf as Fields, NextAction, PROGRAM, ProgramReason,
    ResultSchema,
};
use runs::MessageReply;
use serde_json::{Map, Value, json};

use crate::text;

/// The leaf's path.
pub(crate) const PATH: &str = "runs message";

/// How long the leaf may take, in whole seconds: one call, and its reply waited for 60 seconds.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(90) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns what the leaf's description is made from.
pub(crate) fn described() -> Fields {
    let properties = json!({
        "run": {"type": "string", "description": "The run's id."},
        "id": {"type": "string", "description": "The message's id, which the sender chooses, of 1 to 128 characters: a message sent again with it is taken once (foundations §2.5)."},
        "receive": {"type": "string", "description": "The name of the receive that the message is for, as the run's workflow states it."},
        "payload": {"type": "string", "description": format!("What the message carries. {ANY_VALUE_DESCRIBED}")},
        "out": {"type": "string", "description": "A file to write the whole reply to, as one JSON value, in place of the result."},
    });
    let of_a_run = format!(
        "{PROGRAM} {PATH} 0194b0a8-6c1e-7cc2-9b44-5a1f0f6b2e3d --id approval-7 --receive approved --payload"
    );
    Fields {
        path: PATH.to_owned(),
        description:
            "Send a run a message for one of its receives, and give what the run made of it."
                .to_owned(),
        template: template(
            PATH,
            "<run> --id <id> --receive <receive> --payload <payload> [--out <out>]",
        ),
        parameters: parameters(properties, &["run", "id", "receive", "payload"]),
        examples: vec![
            format!("{of_a_run} '{{\"by\":\"Ada\"}}'{ASKED}"),
            format!("{of_a_run} @approval.json{ASKED}"),
            format!("{of_a_run} @approval.json --out verdict.json{ASKED}"),
        ],
        effect: Effect::Write,
        untrusted: false,
        asks: Asks::Server {
            permissions: vec![Permission::Message],
        },
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<MessageReply>(),
            timeout_seconds: TIMEOUT,
        },
        errors: cli_client::reasons(
            &[
                ProgramReason::NoFile,
                ProgramReason::ReadRefused,
                ProgramReason::FileUnreadable,
                ProgramReason::WriteRefused,
            ],
            &[],
        ),
    }
}

/// Returns the value of the leaf's argument of `member` that `value` gives, as the reader judges it: `--payload` a JSON value's text or an `@` form, and any other as it is written.
///
/// # Errors
///
/// What `--payload` is to be, where `value` is neither.
pub(crate) fn judged(member: &str, value: &str) -> Result<Value, Expected> {
    if member == "payload" {
        AnyValue::form(value)
    } else {
        Ok(Value::String(value.to_owned()))
    }
}

/// Returns what the leaf passes back when it runs with `words`, its arguments but `--server`, `--space` and `--out`, through `client`, with the caller's `files`, from which the payload that `--payload` names is read: the reply whole, the reply cut to what fits a line, and the next action that reads the record of the run that it was sent to, which the server found, since it answered with a reply (command line §10 item 6); or what it met.
///
/// # Errors
///
/// What reading the payload or the call met, and `reply_unread` of a reply that holds no verdict.
pub(crate) async fn ran(
    words: &Map<String, Value>,
    client: &Client,
    files: &mut Files<'_>,
) -> Result<Passed, Box<Met>> {
    let program = |refusal| Box::new(Met::Program(refusal));
    let mut body = Map::new();
    for (member, value) in words {
        let value = if member == "payload" {
            let payload = AnyValue::of(member, text(value)).map_err(program)?;
            payload.read(member, files).await.map_err(program)?
        } else {
            value.clone()
        };
        body.insert(member.clone(), value);
    }
    let reply = client.call(Context::Runs, "message", &body, 0).await?;
    if reply.get("verdict").and_then(Value::as_str).is_none() {
        return Err(reply_unread(Some(200)));
    }
    let run = shell_word(words.get("run").map_or_default(text));
    let read = NextAction {
        command: format!("{PROGRAM} runs read {run}{}", client.asking()),
        description: "Read the run's record.".to_owned(),
    };
    Ok(Passed {
        cut: in_part(&reply),
        result: Value::Object(reply),
        next_actions: vec![read],
    })
}

/// Returns `reply` cut to what fits a line (command line §8): its verdict, and, where it holds a violation, of that `at` and `expected`, each no longer than its first 128 characters and followed by `…` where it was cut, and `found`, whole.
fn in_part(reply: &Map<String, Value>) -> Value {
    let mut part = reply.clone();
    part.retain(|member, _| ["verdict", "violation"].contains(&member.as_str()));
    if let Some(Value::Object(violation)) = part.get_mut("violation") {
        violation.retain(|member, _| ["at", "expected", "found"].contains(&member.as_str()));
        if let Some(Value::String(at)) = violation.get_mut("at") {
            *at = cut_pointer(at);
        }
        if let Some(Value::String(expected)) = violation.get_mut("expected") {
            *expected = cut(expected);
        }
    }
    Value::Object(part)
}

/// Returns `at`, the text of a JSON Pointer, cut as [`cut`] cuts a text, and before a `~` that the cut would part from the `0` or the `1` that it escapes with, so that what is kept is a JSON Pointer too.
fn cut_pointer(at: &str) -> String {
    let kept = cut(at);
    match kept.strip_suffix("~…") {
        Some(before) => format!("{before}…"),
        None => kept,
    }
}
