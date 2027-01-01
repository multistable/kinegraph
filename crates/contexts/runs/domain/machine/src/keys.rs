// SPDX-License-Identifier: Apache-2.0
//! The keys that the machine makes (machine §4): each is made of its parts, in the page's order, and written as the canonical form of the JSON list of those parts. A part that is a key or a tag stands as the list of its own parts, which its text is, and never as a text of it. So two runners that take the same occurrences make the same keys, whatever characters a run's id holds.

use std::num::NonZeroU32;

use canonical::{list, text, whole};
use graphs::Name;
use runs::record::TokenId;
use runs::{ArrivalId, AttemptKey, FinishKey, JobKey, RunId, Tag, TimerKey, TimerName};

/// Returns the root tag, which has no parts: `[]`.
///
/// # Examples
///
/// ```
/// assert_eq!(kinegraph_machine::root_tag().0, "[]");
/// ```
#[must_use]
pub fn root_tag() -> Tag {
    Tag(list([]))
}

/// Returns the key of the job of the firing of `node` under `tag`, in the run `run`: the run's id and the firing. It is the same for every attempt at the job. A process's turn number, which machine §4 adds to the job of a process that takes turns, is no part yet.
///
/// `tag` must be a tag that the machine wrote: the key is canonical only where the tag is, and the tag's text is not checked.
///
/// # Examples
///
/// ```
/// use graphs::Name;
/// use kinegraph_machine::{job_key, root_tag};
/// use runs::RunId;
///
/// let job = job_key(&RunId("r1".to_owned()), &Name("restock".to_owned()), &root_tag());
/// assert_eq!(job.0, r#"["r1",["restock",[]]]"#);
/// ```
#[must_use]
pub fn job_key(run: &RunId, node: &Name, tag: &Tag) -> JobKey {
    JobKey(list([
        text(&run.0).as_str(),
        firing_key(node, tag).as_str(),
    ]))
}

/// Returns the key of the attempt numbered `number` at the job `job`: the job's key, as the list of its parts, and the number. It is the key of `run`.
///
/// `job` must be a key that [`job_key`] made: its text is not checked.
#[must_use]
pub fn attempt_key(job: &JobKey, number: NonZeroU32) -> AttemptKey {
    AttemptKey(list([job.0.as_str(), whole(number.get()).as_str()]))
}

/// Returns the key of the timer named `name` that the firing of `node` under `tag` sets in the run `run`, numbered `number` among the timers of that name that the firing has set: the run's id, the firing, the timer's name and the number. It is the key of `set_timer`, and the key that `timer_fired` names.
///
/// `tag` must be a tag that the machine wrote: the key is canonical only where the tag is, and the tag's text is not checked.
///
/// # Examples
///
/// ```
/// use std::num::NonZeroU32;
///
/// use graphs::Name;
/// use kinegraph_machine::{root_tag, timer_key};
/// use runs::{RunId, TimerName};
///
/// let run = RunId("r1".to_owned());
/// let timer = timer_key(&run, &Name("hold".to_owned()), &root_tag(), TimerName::Wait, NonZeroU32::MIN);
/// assert_eq!(timer.0, r#"["r1",["hold",[]],"wait",1]"#);
/// ```
#[must_use]
pub fn timer_key(
    run: &RunId,
    node: &Name,
    tag: &Tag,
    name: TimerName,
    number: NonZeroU32,
) -> TimerKey {
    // The timer's name as machine §4 gives it, which is the name that a state writes.
    let name = match name {
        TimerName::Wait => "wait",
    };
    TimerKey(list([
        text(&run.0).as_str(),
        firing_key(node, tag).as_str(),
        text(name).as_str(),
        whole(number.get()).as_str(),
    ]))
}

/// Returns the key of the end of the run `run`: the run's id and the word `finish`. It is the key of `finish`.
#[must_use]
pub fn finish_key(run: &RunId) -> FinishKey {
    FinishKey(list([text(&run.0).as_str(), text("finish").as_str()]))
}

/// Returns the id of the token that the firing of `node` under `tag` emitted on `port`: the firing and the port (machine §4). A firing emits on a port once, so its token's id is its firing's key and the port. It is the id that a record writes of the token (record §2.4).
///
/// `tag` must be a tag that the machine wrote: the id is canonical only where the tag is, and the tag's text is not checked.
///
/// # Examples
///
/// ```
/// use graphs::Name;
/// use kinegraph_machine::{root_tag, token_id};
///
/// let token = token_id(&Name("restock".to_owned()), &root_tag(), &Name("main".to_owned()));
/// assert_eq!(token.0, r#"[["restock",[]],"main"]"#);
/// ```
#[must_use]
pub fn token_id(node: &Name, tag: &Tag, port: &Name) -> TokenId {
    TokenId(list([
        firing_key(node, tag).as_str(),
        text(&port.0).as_str(),
    ]))
}

/// Returns the id of the token that the arrival whose id is `id` made: the arrival's id, which is written with the word `arrival` first (machine §2, §4). It is the id that a record writes of the token (record §2.4).
pub(crate) fn arrival_token_id(id: &ArrivalId) -> TokenId {
    TokenId(list([text("arrival").as_str(), text(&id.0).as_str()]))
}

/// Returns the tag that the token whose id is `token` makes, on `port` of `node`: the node, the port and the token's id (machine §4).
pub(crate) fn tag_made(node: &Name, port: &Name, token: &TokenId) -> Tag {
    Tag(list([
        text(&node.0).as_str(),
        text(&port.0).as_str(),
        token.0.as_str(),
    ]))
}

/// Returns the key of the firing of `node` under `tag`, the list of the two (machine §4), as it stands in the key or the id that it is a part of: a job's, a timer's, a token's, or that of an emission that a rehearsal makes (scenario §4).
///
/// `tag` must be a tag that the machine wrote: the key is canonical only where the tag is, and the tag's text is not checked.
///
/// # Examples
///
/// ```
/// use graphs::Name;
/// use kinegraph_machine::{firing_key, root_tag};
///
/// assert_eq!(firing_key(&Name("restock".to_owned()), &root_tag()), r#"["restock",[]]"#);
/// ```
#[must_use]
pub fn firing_key(node: &Name, tag: &Tag) -> String {
    list([text(&node.0).as_str(), tag.0.as_str()])
}
