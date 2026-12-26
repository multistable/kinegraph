// SPDX-License-Identifier: Apache-2.0
//! `runs read <run>`: the call `read` (API §7.1, record §4), of a run's whole record, or of its update after a number, held for a change where `--wait-seconds` asks it (API §6), and the reply, the record or the update, as its result.
//!
//! The record holds what the run carried, so the result is untrusted (command line §11). A record whose line would be past its bound, or nest past the deepest that is read, is given cut to what fits a line, a `CutRecord`: its `number`, of `run` the fields that hold no content, its id, its workflow, its revision, its status, when it started and when it ended, and, in place of each list of the record, a count of its items under `counts`, with `result_cut`; `--out` writes the whole record to a file in its place (command line §10). Its result's schema is `ReadResult`, which the reply whole and the cut record each pass. Its line's `args` hold `after` and `wait_seconds` as the numbers that they write, as its parameters state them.
//!
//! Where the run has not ended, the next action reads what changes in the record after its number, held for a minute: in every reply but one that holds the run's own fields of a run that has ended, so an update that leaves them out, as one in which they did not change does, is read on too, by the id that the leaf asked about, which the server found. A caller who asks with `--after` about a run that has already ended is answered with nothing new and no `run`, and is given that next action again: `runs wait` is the leaf that waits for a run to end.

use std::num::{NonZeroU32, NonZeroU64};
use std::ops::RangeInclusive;
use std::path::PathBuf;

use access::Permission;
use cli_client::{Met, Options, reply_unread, timed_out, within, written_out};
use cli_runtime::{Place, shell_word};
use output::{
    Asks, Context, CutRecord, CutRun, Effect, InvalidArgument, Lasting, Leaf as Fields,
    LeafDescription, Line, NextAction, PROGRAM, ProgramReason, ProgramRefusal, ReadResult,
    ResultSchema,
};
use runs::{MOST_AGREED, WaitSeconds};
use serde_json::{Map, Value, json};

use crate::{parameters, refused, template, text};

/// The leaf's path.
pub(crate) const PATH: &str = "runs read";

/// How long the leaf may take, in whole seconds: one call, held for 60 seconds at most, and its reply waited for 60 seconds beyond.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(150) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// What `--after` is to be.
const AFTER: &str = "a whole number of the record, from 1";

/// What `--wait-seconds` is to be.
const WAIT: &str = "a whole number of seconds, from 0 to 60";

/// Returns what the leaf's description is made from.
pub(crate) fn described() -> Fields {
    let most = WaitSeconds::MOST.seconds();
    let properties = json!({
        "run": {"type": "string", "description": "The run's id."},
        "after": {"type": "integer", "minimum": 1, "maximum": MOST_AGREED, "description": "A number of the record: what changed after it is read in place of the whole record."},
        "wait_seconds": {"type": "integer", "minimum": 0, "maximum": most, "description": "How long the server holds the read for a change after `after`, in whole seconds."},
        "out": {"type": "string", "description": "A file to write the whole record to, as one JSON value, in place of the result."},
    });
    Fields {
        path: PATH.to_owned(),
        description: "Read a run's record in the space, whole or what changed after a number, held for a change where asked.".to_owned(),
        template: template(
            PATH,
            "<run> [--after <after>] [--wait-seconds <wait_seconds>] [--out <out>]",
        ),
        parameters: parameters(properties, &["run"]),
        examples: vec![
            format!("{PROGRAM} {PATH} 0194b0a8-6c1e-7cc2-9b44-5a1f0f6b2e3d --space shop"),
            format!(
                "{PROGRAM} {PATH} 0194b0a8-6c1e-7cc2-9b44-5a1f0f6b2e3d --after 3 --wait-seconds 60 --space shop"
            ),
            format!(
                "{PROGRAM} {PATH} 0194b0a8-6c1e-7cc2-9b44-5a1f0f6b2e3d --out record.json --space shop"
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

/// What the leaf's words ask: where it asks, the call's body, the file to write the record to, and how long the read is held.
struct Asked {
    /// The server and the space that the words give.
    options: Options,
    /// The call's body, with `after` and `wait_seconds` as numbers.
    body: Map<String, Value>,
    /// The file to write the whole record to, where `--out` gives one.
    out: Option<PathBuf>,
    /// How long the read is held, in whole seconds.
    wait: u32,
}

/// Returns what the leaf's words ask, judged in their order.
///
/// # Errors
///
/// `invalid_argument` of the first option whose value is not understood.
fn asked(args: &Map<String, Value>) -> Result<Asked, ProgramRefusal> {
    let mut asked = Asked {
        options: Options::default(),
        body: Map::new(),
        out: None,
        wait: 0,
    };
    for (member, value) in args {
        if let Some(judged) = asked.options.take(member, text(value)) {
            judged?;
            continue;
        }
        let number = match member.as_str() {
            "after" => whole(text(value), 1..=MOST_AGREED, "--after", AFTER)?,
            "wait_seconds" => {
                let most = u64::from(WaitSeconds::MOST.seconds());
                let seconds = whole(text(value), 0..=most, "--wait-seconds", WAIT)?;
                asked.wait = u32::try_from(seconds).unwrap_or(u32::MAX);
                seconds
            }
            "out" => {
                asked.out = Some(PathBuf::from(text(value)));
                continue;
            }
            _ => {
                asked.body.insert(member.clone(), value.clone());
                continue;
            }
        };
        asked.body.insert(member.clone(), number.into());
    }
    Ok(asked)
}

/// Runs the leaf with `args`, as `asking` gives it to ask, and returns its line.
pub(crate) fn ran(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    asking: cli_client::Asking<'_>,
) -> Result<Line, cli_client::Fault> {
    let Asked {
        options,
        body,
        out,
        wait,
    } = match asked(args) {
        Ok(asked) => asked,
        Err(refusal) => return refused(leaf, args, &Place::default(), &Met::Program(refusal)),
    };
    let mut numbered = args.clone();
    for member in ["after", "wait_seconds"] {
        if let Some(number) = body.get(member) {
            numbered.insert(member.to_owned(), number.clone());
        }
    }
    let args = &numbered;
    let client = match cli_client::Client::told(asking.judged, options, asking.variables) {
        Ok(client) => client,
        Err(untold) => return refused(leaf, args, &untold.place, &Met::Program(untold.refusal)),
    };
    let place = client.place();
    let work = client.call(Context::Runs, "read", &body, wait);
    let reply = match within(TIMEOUT, work)? {
        None => return refused(leaf, args, place, &Met::Program(timed_out(TIMEOUT))),
        Some(Err(met)) => return refused(leaf, args, place, &met),
        Some(Ok(reply)) => reply,
    };
    let Some(number) = (reply.get("number").and_then(Value::as_u64)).and_then(NonZeroU64::new)
    else {
        return refused(leaf, args, place, &reply_unread(Some(200)));
    };
    let asked = args.get("run").map(text).unwrap_or_default();
    let next_actions = (held(&reply, number.get(), asked, &client).into_iter())
        .chain([cli_runtime::describe_leaf(PATH)])
        .collect();
    let result = Value::Object(reply);
    let cut = cut(&result, number);
    match out {
        Some(named) => match written_out(&named, &result, asking.files.folder) {
            Ok(out) => Ok(cli_runtime::out_line(
                leaf,
                args,
                place,
                &out,
                next_actions,
            )?),
            Err(refusal) => refused(leaf, args, place, &Met::Program(refusal)),
        },
        None => Ok(cli_runtime::passed_line(
            leaf,
            args,
            place,
            &result,
            |_| cut,
            next_actions,
        )),
    }
}

/// Returns the next action that reads what changes in a record after `number`, held for a minute, where its run has not ended: of the run that the reply names, or else of `asked`, the run that the leaf asked about, which the server found, since it answered with a reply (command line §10 item 6). Where the reply holds the run's own fields and the run has ended, there is none.
fn held(
    reply: &Map<String, Value>,
    number: u64,
    asked: &str,
    client: &cli_client::Client,
) -> Option<NextAction> {
    let run = match reply.get("run") {
        Some(run) if run.get("ended_at").is_some() => return None,
        Some(run) => run.get("run").and_then(Value::as_str).unwrap_or(asked),
        None => asked,
    };
    Some(NextAction {
        command: format!(
            "{PROGRAM} {PATH} {} --after {number} --wait-seconds {}{}",
            shell_word(run),
            WaitSeconds::MOST.seconds(),
            client.asking()
        ),
        description: "Read what changes in the record next, the read held for a minute at most."
            .to_owned(),
    })
}

/// Returns the whole number that `value` writes in its digits, within `bound`.
///
/// # Errors
///
/// `invalid_argument` of `option`, which is to be `expected`, where `value` writes none within the bound.
fn whole(
    value: &str,
    bound: RangeInclusive<u64>,
    option: &str,
    expected: &str,
) -> Result<u64, ProgramRefusal> {
    let digits = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
    let read = (value.parse::<u64>().ok()).filter(|number| digits && bound.contains(number));
    read.ok_or_else(|| {
        ProgramRefusal::InvalidArgument(InvalidArgument {
            argument: option.to_owned(),
            expected: expected.to_owned(),
            valid: None,
        })
    })
}

/// Returns the record numbered `number` cut to what fits a line: its number, of its run the fields that hold no content of the run's, and a count of each of its lists.
fn cut(record: &Value, number: NonZeroU64) -> Value {
    let run = record.get("run").and_then(|run| {
        let field = |name: &str| run.get(name).cloned();
        Some(CutRun {
            run: serde_json::from_value(field("run")?).ok()?,
            workflow: serde_json::from_value(field("workflow")?).ok()?,
            revision: serde_json::from_value(field("revision")?).ok()?,
            status: run.get("status")?.as_str()?.to_owned(),
            started_at: serde_json::from_value(field("started_at")?).ok()?,
            ended_at: field("ended_at").and_then(|ended| serde_json::from_value(ended).ok()),
        })
    });
    let counts = (record.as_object().into_iter().flatten())
        .filter_map(|(member, value)| {
            let items = value.as_array()?;
            Some((
                member.clone(),
                u64::try_from(items.len()).unwrap_or(u64::MAX),
            ))
        })
        .collect();
    let cut = CutRecord {
        number,
        run,
        counts,
    };
    serde_json::to_value(cut).unwrap_or_default()
}
