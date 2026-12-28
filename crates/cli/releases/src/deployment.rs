// SPDX-License-Identifier: Apache-2.0
//! `releases deployment <number>`: the call `deployment` (API §7.2, deployments §5, §7), of one deployment of the space by its number, and the reply, the deployment with its evidence, as its result.
//!
//! The deployment holds its labels and its evidence as whoever made it gave them, so the result is untrusted (command line §11). A plan or a deployment whose line would be past its bound is cut by [`cut`], which all three leaves of releases share: how many of its changes are of each `change`, and of a deployment its number (command line §8).

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use access::Permission;
use cli_client::{ASKED, Client, Met, Passed, parameters, reply_unread, template};
use cli_runtime::Expected;
use output::{
    Asks, Context, CutChanges, DeploymentResult, Effect, Lasting, Leaf as Fields, PROGRAM,
    ProgramReason, ResultSchema,
};
use serde_json::{Map, Value, json};

/// The leaf's path.
pub(crate) const PATH: &str = "releases deployment";

/// How long the leaf may take, in whole seconds: one call, and its reply waited for 60 seconds.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(90) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// What a deployment's number is to be.
const NUMBER: &str = "a whole number of a deployment, from 1";

/// Returns what the leaf's description is made from.
pub(crate) fn described() -> Fields {
    let properties = json!({
        "number": {"type": "integer", "minimum": 1, "maximum": u32::MAX, "description": "The deployment's number in the space."},
        "out": {"type": "string", "description": "A file to write the whole deployment to, as one JSON value, in place of the result."},
    });
    Fields {
        path: PATH.to_owned(),
        description: "Read one deployment of the space by its number, with its evidence."
            .to_owned(),
        template: template(PATH, "<number> [--out <out>]"),
        parameters: parameters(properties, &["number"]),
        examples: vec![
            format!("{PROGRAM} {PATH} 1{ASKED}"),
            format!("{PROGRAM} {PATH} 1 --out deployment.json{ASKED}"),
        ],
        effect: Effect::Read,
        untrusted: true,
        asks: Asks::Server {
            permissions: vec![Permission::Read],
        },
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<DeploymentResult>(),
            timeout_seconds: TIMEOUT,
        },
        errors: cli_client::reasons(&[ProgramReason::WriteRefused], &[]),
    }
}

/// Returns the value of a deployment's number that `value` writes in its digits, as the reader judges it: the number, from 1 to the most that 32 bits hold.
///
/// # Errors
///
/// What a deployment's number is to be, where `value` writes no such number.
pub(crate) fn number_judged(value: &str) -> Result<Value, Expected> {
    let digits = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
    (value.parse::<u32>().ok())
        .filter(|number| digits && *number >= 1)
        .map(Value::from)
        .ok_or_else(|| Expected(NUMBER.to_owned()))
}

/// Returns what the leaf passes back when it runs with `words`, its arguments but `--server`, `--space` and `--out`, which are the call's body, through `client`: the deployment, whole and cut, and the next action that describes the leaf; or what it met.
///
/// # Errors
///
/// What the call met, and `reply_unread` of a reply that holds no deployment's number.
pub(crate) async fn ran(words: &Map<String, Value>, client: &Client) -> Result<Passed, Box<Met>> {
    let reply = client
        .call(Context::Releases, "deployment", words, 0)
        .await?;
    let number = numbered(&reply)?;
    let result = Value::Object(reply);
    Ok(Passed {
        cut: cut(&result, Some(number)),
        result,
        next_actions: vec![cli_runtime::describe_leaf(PATH)],
    })
}

/// Returns the number of the deployment that `reply`, a reply of `deploy` or of `deployment`, states (API §7.2).
///
/// # Errors
///
/// `reply_unread` of a reply that holds no deployment's number: a whole number from 1 that 32 bits hold.
pub fn numbered(reply: &Map<String, Value>) -> Result<NonZeroU32, Box<Met>> {
    (reply.get("number").and_then(Value::as_u64))
        .and_then(|number| u32::try_from(number).ok())
        .and_then(NonZeroU32::new)
        .ok_or_else(|| reply_unread(Some(200)))
}

/// Returns a plan or a deployment cut to what fits a line: of a deployment, `number`, and how many of its `changes` are of each `change`, by the word as the reply writes it.
pub(crate) fn cut(reply: &Value, number: Option<NonZeroU32>) -> Value {
    let counts = counted(reply);
    serde_json::to_value(CutChanges { number, counts }).unwrap_or_default()
}

/// Returns how many of the `changes` of `reply`, a plan or a deployment, are of each `change`, by the word as the reply writes it: the counts of a cut (command line §8), which `dev`'s `deployed` holds past an event's bound (project §5).
#[must_use]
pub fn counted(reply: &Value) -> BTreeMap<String, u64> {
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    let changes = (reply.get("changes").and_then(Value::as_array))
        .into_iter()
        .flatten();
    for change in changes.filter_map(|change| change.get("change")?.as_str()) {
        *counts.entry(change.to_owned()).or_default() += 1;
    }
    counts
}
