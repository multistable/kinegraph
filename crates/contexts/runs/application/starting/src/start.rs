// SPDX-License-Identifier: Apache-2.0
//! [`start`]: a start by name, judged as starts §2 says, kept with its record's first write and handed to the runner (API §7.1).

use access::Space;
use deploying::{NotChecked, live_revision};
use graphs::{Digest, Finding};
use kept_deployments::KeptDeployments;
use kept_runs::{Keep, KeptRuns, KeptStart, NotKept, NotRead};
use machine::{Seen, judge_start, record_at_start};
use runner::{Clock, Runner};
use runs::record::RecordWrite;
use runs::{Instant, RunId, Start, StartRefusal, StartReply, StartStep, StartVerdict};
use serde_json::Value;
use uuid::{NoContext, Timestamp, Uuid};

use crate::CheckedGraphs;

/// Why `start` answers no reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotStarted {
    /// The start is refused, at the step that the refusal names (starts §2), and makes no run.
    Refused(StartRefusal),
    /// What keeps the runs or the deployments did not serve the call; or the workflow's live revision is one that this build's check refuses, which a newer build deployed (starts §2), and a server of that build takes the same start. Where it is answered after the start was handed to what keeps the runs, whether the start was kept is not known.
    Unavailable,
    /// What keeps the runs or the deployments holds what cannot be read back as it was kept, or answers what it never answers: a value or a row that cannot be read back; a live revision under whose digest no revision is kept, or whose texts are not the revision kept; or a start's keep answered as of a run that is not kept, or of one that ended.
    Unreadable,
}

/// Returns the reply of runs' `start` to `body` in `space`, which the principal named `started_by` asks (API §7.1): the run that its key names, `duplicate`, or the run that it starts, `started` (starts §2, §3).
///
/// Judged in the order of starts §2: where `body` carries a key that names a run of its workflow in the space, as `kept` keeps it, that run; otherwise the workflow's live revision, as `deployments` keeps it, its graph from `graphs`, and the machine's judging by that graph. `clock` is read once where the start is judged, and not where it is answered before, and that instant is the start's, the one that its record's first write is made at, and the time of its run's id, a UUID of version 7 (starts §2). What passes is kept by `kept`, with the record's first write, and handed to `runner`: where `kept` finds that another start with the key was kept first, that one's run is answered `duplicate`; and the start is answered `started` whatever `runner` answers, since a kept start is carried out with no call asking again: where it is not at once, which is logged, by the Temporal runner's look at its runs (Temporal runner §8), and under the local runner by the server that starts next (local §6).
///
/// # Errors
///
/// [`NotStarted::Refused`] where no workflow of the name is live in the space, at `workflow` with no violation, or where the machine refuses the start; [`NotStarted::Unavailable`] where the revision's check refuses it, which is logged with its digest and each finding's rule; and [`NotStarted::Unavailable`] and [`NotStarted::Unreadable`] as `kept`, `deployments` and `graphs` answer. A start that is refused keeps nothing.
#[expect(
    clippy::too_many_arguments,
    reason = "each port is its own argument, as each use case of the crate takes them, beside the three that the call gives"
)]
pub async fn start(
    kept: &impl KeptRuns,
    deployments: &impl KeptDeployments,
    graphs: &CheckedGraphs,
    runner: &impl Runner,
    clock: &impl Clock,
    space: &Space,
    started_by: &str,
    body: &Start,
) -> Result<StartReply, NotStarted> {
    let duplicate = |run| StartReply {
        verdict: StartVerdict::Duplicate,
        run,
    };
    if let Some(key) = &body.key
        && let Some(run) = (kept.named(space, &body.workflow, key).await).map_err(not_read)?
    {
        return Ok(duplicate(run));
    }
    let revision = (live_revision(deployments, space, &body.workflow).await)
        .map_err(|not_read| match not_read {
            deploying::NotRead::Unavailable => NotStarted::Unavailable,
            deploying::NotRead::Unreadable => NotStarted::Unreadable,
        })?
        .ok_or(NotStarted::Refused(StartRefusal {
            step: StartStep::Workflow,
            violation: None,
        }))?;
    let graph = (graphs
        .graph(deployments, space, &body.workflow, &revision)
        .await)
        .map_err(|not_checked| unchecked(space, &revision, not_checked))?;
    let now = clock.now();
    let event = Value::Object(body.event.clone().unwrap_or_default());
    let started = judge_start(
        &graph,
        run_at(now),
        space.clone(),
        body.trigger.as_ref(),
        event,
    )
    .map_err(NotStarted::Refused)?;
    let seen = Seen {
        workflow: body.workflow.clone(),
        key: body.key.clone(),
        started_by: Some(started_by.to_owned()),
        labels: body.labels.clone().unwrap_or_default(),
    };
    let record = RecordWrite::of(&record_at_start(&revision, &started, now, &seen), None);
    let run = started.run.clone();
    let kept_start = KeptStart {
        workflow: body.workflow.clone(),
        key: body.key.clone(),
        revision,
        started,
        at: now,
        record,
    };
    match kept.start(space, &kept_start).await.map_err(not_kept)? {
        Keep::Named(named) => Ok(duplicate(named)),
        Keep::Kept => {
            if runner.carry_out(space, &run).await.is_err() {
                log::warn!(
                    "the run {} of the space {} was kept and not carried out at once: the Temporal runner carries it out at its next look, and the local runner when a server starts next",
                    run.0,
                    space.as_str()
                );
            }
            Ok(StartReply {
                verdict: StartVerdict::Started,
                run,
            })
        }
    }
}

/// Returns a run's id made at `now`: a UUID of version 7 whose time is `now`'s whole milliseconds since the Unix epoch, and whose other bits are random, written in lower case (starts §2).
fn run_at(now: Instant) -> RunId {
    let milliseconds = now.unix_milliseconds();
    let nanoseconds = u32::try_from(milliseconds % 1_000).unwrap_or_default() * 1_000_000;
    let time = Timestamp::from_unix(NoContext, milliseconds / 1_000, nanoseconds);
    RunId(Uuid::new_v7(time).hyphenated().to_string())
}

/// Returns what `start` answers where what keeps the runs answers `not_read`.
const fn not_read(not_read: NotRead) -> NotStarted {
    match not_read {
        NotRead::Unavailable => NotStarted::Unavailable,
        NotRead::Unreadable => NotStarted::Unreadable,
    }
}

/// Returns what `start` answers where what keeps the runs does not answer the start as kept, `not_kept`. At [`NotKept::Unavailable`] the start may be kept, and the answer does not say. A start is never answered [`NotKept::NoRun`] or [`NotKept::Ended`], and one that is would be the store's fault.
const fn not_kept(not_kept: NotKept) -> NotStarted {
    match not_kept {
        NotKept::Unavailable => NotStarted::Unavailable,
        NotKept::Unreadable | NotKept::NoRun | NotKept::Ended => NotStarted::Unreadable,
    }
}

/// Returns what `start` answers where the graph of the revision `digest` in `space` is not checked, `not_checked`: a revision that the check refuses is logged with its digest and each finding's rule, and nothing that the revision states.
fn unchecked(space: &Space, digest: &Digest, not_checked: NotChecked) -> NotStarted {
    match not_checked {
        NotChecked::Unavailable => NotStarted::Unavailable,
        NotChecked::NotFound | NotChecked::Unreadable => NotStarted::Unreadable,
        NotChecked::Refused(findings) => {
            log::warn!(
                "the live revision {} of the space {} is refused by this build's check, by the rules {}: a newer build deployed it",
                digest.as_str(),
                space.as_str(),
                rule_names(&findings)
            );
            NotStarted::Unavailable
        }
    }
}

/// Returns how a line names the rules by which this build's check refuses a revision: the rule of each of `findings`, in their order, joined by `, `, and nothing else of them, which may hold what the revision states. [`not_given`]'s example shows it.
#[must_use]
pub(crate) fn rule_names(findings: &[Finding]) -> String {
    let rules: Vec<&str> = (findings.iter())
        .map(|finding| finding.rule.name())
        .collect();
    rules.join(", ")
}

/// Returns what a runner's line says of why the graph of a run's revision, `revision`, is not given, `not_checked`: of the revision's digest and the rules' names as `rule_names` writes them, and nothing that the run holds (security §4). Both runners say it in these words.
///
/// # Examples
///
/// ```
/// use deploying::NotChecked;
/// use graphs::{Digest, Finding, Rule};
/// use kinegraph_starting::not_given;
/// use runs::Pointer;
///
/// let revision = Digest::from_sha256([0; 32]);
/// assert_eq!(
///     not_given(&revision, &NotChecked::NotFound),
///     "no revision is kept under its revision's digest"
/// );
/// let finding = |rule| Finding {
///     at: Pointer::root(),
///     location: None,
///     rule,
///     message: "It is wrong.".to_owned(),
/// };
/// let refused = NotChecked::Refused(vec![finding(Rule::OutOfBounds), finding(Rule::NotJson)]);
/// assert_eq!(
///     not_given(&revision, &refused),
///     format!(
///         "this build's check refuses its revision {}, by the rules out_of_bounds, not_json",
///         revision.as_str()
///     )
/// );
/// ```
#[must_use]
pub fn not_given(revision: &Digest, not_checked: &NotChecked) -> String {
    match not_checked {
        NotChecked::Unavailable => "what keeps the deployments did not serve the call".to_owned(),
        NotChecked::NotFound => "no revision is kept under its revision's digest".to_owned(),
        NotChecked::Unreadable => {
            "its revision cannot be read back, or its texts are not the revision that they were kept as".to_owned()
        }
        NotChecked::Refused(findings) => format!(
            "this build's check refuses its revision {}, by the rules {}",
            revision.as_str(),
            rule_names(findings)
        ),
    }
}
