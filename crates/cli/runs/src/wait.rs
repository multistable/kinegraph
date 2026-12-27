// SPDX-License-Identifier: Apache-2.0
//! `runs wait <run>`: the call `read` (API §7.1), held and asked again until the run has ended, and one answer, the run's whole record, as `runs read` gives it where it is given no `--after` (command line §8).
//!
//! The leaf reads the whole record first, since a held read needs `after` (API §7.1). Where that record's run has ended, it holds `ended_at` (record §2.1), and the record is the answer. Otherwise the leaf asks for what changes after the record's number, held for as long as the API allows (API §6), and asks again, after the number of each reply, where the reply comes back with the run not ended: with nothing new, with no `run`, or with a `run` that holds no `ended_at`. A reply that shows the run ended is an update, which holds only what changed, so the leaf then reads the whole record once more, unheld, and gives it. Each call's reply is waited for 60 seconds beyond its hold (command line §6), and the leaf ends where its time is up first, whatever call is open, refused as `leaf_timed_out` (command line §7).
//!
//! The result is untrusted (command line §11), cut as `runs read`'s is where its line would be past its bound, and written whole to the file that `--out` names (command line §8, §10). A server's problem on any call is the leaf's refusal, carried whole (command line §5).

use std::num::{NonZeroU32, NonZeroU64};

use access::Permission;
use cli_client::{Client, Met, Passed, reply_unread};
use output::{
    Asks, Context, Effect, Lasting, Leaf as Fields, PROGRAM, ProgramReason, ReadResult,
    ResultSchema,
};
use runs::WaitSeconds;
use serde_json::{Map, Value, json};

use cli_client::{ASKED, parameters, template};

use crate::read;

/// The leaf's path.
pub(crate) const PATH: &str = "runs wait";

/// How long the leaf may take, in whole seconds: less than two minutes, since a caller that gives a command two minutes of its own still reads the leaf's line, and `leaf_timed_out` is transient, so that caller runs the same invocation again.
pub(crate) const TIMEOUT: NonZeroU32 = match NonZeroU32::new(100) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns what the leaf's description is made from.
pub(crate) fn described() -> Fields {
    let properties = json!({
        "run": {"type": "string", "description": "The run's id."},
        "out": {"type": "string", "description": "A file to write the whole record to, as one JSON value, in place of the result."},
    });
    Fields {
        path: PATH.to_owned(),
        description: "Wait for a run in the space to end, reading its record held and again until it has, and give its whole record.".to_owned(),
        template: template(PATH, "<run> [--out <out>]"),
        parameters: parameters(properties, &["run"]),
        examples: vec![
            format!("{PROGRAM} {PATH} 0194b0a8-6c1e-7cc2-9b44-5a1f0f6b2e3d{ASKED}"),
            format!(
                "{PROGRAM} {PATH} 0194b0a8-6c1e-7cc2-9b44-5a1f0f6b2e3d --out record.json{ASKED}"
            ),
        ],
        effect: Effect::Read,
        untrusted: true,
        asks: Asks::Server {
            permissions: vec![Permission::Read],
        },
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<ReadResult>(),
            timeout_seconds: TIMEOUT,
        },
        errors: cli_client::reasons(&[ProgramReason::WriteRefused], &[]),
    }
}

/// Returns what the leaf passes back when it runs with `words`, its arguments but `--server`, `--space` and `--out`, through `client`: the run's whole record once the run has ended, the record cut to what fits a line, and the next action that describes the leaf; or what it met.
///
/// # Errors
///
/// What a call met, and `reply_unread` of a reply that holds no record's number.
pub(crate) async fn ran(words: &Map<String, Value>, client: &Client) -> Result<Passed, Box<Met>> {
    let mut record = client.call(Context::Runs, "read", words, 0).await?;
    let mut number = number_of(&record)?;
    if !ended(&record) {
        let hold = WaitSeconds::MOST.seconds();
        loop {
            let mut after = words.clone();
            after.insert("after".to_owned(), Value::from(number.get()));
            after.insert("wait_seconds".to_owned(), Value::from(hold));
            let update = (client.call(Context::Runs, "read", &after, u32::from(hold))).await?;
            number = number_of(&update)?;
            if ended(&update) {
                break;
            }
        }
        record = client.call(Context::Runs, "read", words, 0).await?;
        number = number_of(&record)?;
    }
    let result = Value::Object(record);
    let cut = read::cut(&result, number);
    Ok(Passed {
        result,
        cut,
        next_actions: vec![cli_runtime::describe_leaf(PATH)],
    })
}

/// Returns the number of `reply`, a record or an update.
///
/// # Errors
///
/// `reply_unread`, with the status 200, where it holds no record's number.
fn number_of(reply: &Map<String, Value>) -> Result<NonZeroU64, Box<Met>> {
    (reply.get("number").and_then(Value::as_u64))
        .and_then(NonZeroU64::new)
        .ok_or_else(|| reply_unread(Some(200)))
}

/// Returns whether `reply`, a record or an update, shows that its run has ended: it holds the run's own fields, with `ended_at` among them (record §2.1).
fn ended(reply: &Map<String, Value>) -> bool {
    reply
        .get("run")
        .is_some_and(|run| run.get("ended_at").is_some())
}
