// SPDX-License-Identifier: Apache-2.0
//! What the suite keeps: the starts, each with the record's first write, and the texts of the parts that it writes. A text is written as no part is, past ASCII, with tabs and carriage returns, and one is no JSON at all: what keeps them reads none.

use std::num::NonZeroU64;

use access::Space;
use graphs::{Digest, Name, WorkflowName};
use runs::record::{PartKind, PartText, RecordWrite};
use runs::{Instant, RunId, StartKey, Started};
use serde_json::json;

use crate::KeptStart;

/// The names, the keys and the instant from which the suite makes its starts.
pub(super) struct Made {
    /// The workflow of most starts.
    pub(super) refunds: WorkflowName,
    /// A second workflow, which keeps a start with `refunds`' key.
    pub(super) orders: WorkflowName,
    /// The key of most starts.
    pub(super) key: StartKey,
    /// A key of 100,000 characters: a key has no bound but the body's (starts §3).
    pub(super) long: StartKey,
    /// The long key without its last character.
    pub(super) shorter: StartKey,
    /// A key that no start of the suite is kept under.
    pub(super) unkept: StartKey,
    /// The digest of the revision that every start runs.
    revision: Digest,
    /// The trigger of every start.
    trigger: Name,
    /// The instant at which every start is taken.
    at: Instant,
}

impl Made {
    /// Returns what the suite makes its starts from, or none where a text of its own is not the name, the key, the digest or the instant that it is to be.
    pub(super) fn new() -> Option<Self> {
        let long = "k".repeat(99_999) + "é";
        Some(Self {
            refunds: WorkflowName::written("refunds")?,
            orders: WorkflowName::written("orders")?,
            key: StartKey::new("order-42".to_owned())?,
            unkept: StartKey::new("order-43".to_owned())?,
            shorter: StartKey::new(long.chars().take(99_999).collect())?,
            long: StartKey::new(long)?,
            revision: format!("sha256:{}", "a".repeat(64)).parse().ok()?,
            trigger: Name::written("by_hand")?,
            at: "2026-12-23T12:00:00Z".parse().ok()?,
        })
    }

    /// Returns a start in `space` of the run `run` of `workflow`, with `key` where it has one, as [`suite_start`] makes it, by the suite's trigger, of its revision and at its instant.
    pub(super) fn start(
        &self,
        space: &Space,
        run: &str,
        workflow: &WorkflowName,
        key: Option<&StartKey>,
    ) -> KeptStart {
        suite_start(
            (space, run),
            workflow,
            key,
            &self.trigger,
            &self.revision,
            self.at,
        )
    }
}

/// Returns a start that a port's suite keeps: in `space` of the run `run` of `workflow`, with `key` where it has one, by `trigger`, of `revision`, taken at `at`; its event and its input are each `{"order": run}`, and its record's first write, numbered 1, holds the run's own fields, `pending` and changed at 1, and does not end the run. This port's suite makes each of its starts so, and so does that of `kept-starts`.
#[must_use]
pub fn suite_start(
    (space, run): (&Space, &str),
    workflow: &WorkflowName,
    key: Option<&StartKey>,
    trigger: &Name,
    revision: &Digest,
    at: Instant,
) -> KeptStart {
    KeptStart {
        workflow: workflow.clone(),
        key: key.cloned(),
        revision: revision.clone(),
        started: Started {
            run: RunId(run.to_owned()),
            trigger: trigger.clone(),
            event: json!({"order": run}),
            input: json!({"order": run}),
            space: space.clone(),
        },
        at,
        record: write(1, vec![pending(run)]),
    }
}

/// Returns the write numbered `number` of `parts`, which does not end the run.
pub(super) fn write(number: u64, parts: Vec<PartText>) -> RecordWrite {
    RecordWrite {
        number: numbered(number),
        parts,
        ends: false,
    }
}

/// Returns the write numbered `number` of `parts`, which ends the run.
pub(super) fn end(number: u64, parts: Vec<PartText>) -> RecordWrite {
    RecordWrite {
        ends: true,
        ..write(number, parts)
    }
}

/// Returns the record's number `number`, counted from 1, so that 0 is 1 too: the number of a write that a port's suite makes.
#[must_use]
pub const fn numbered(number: u64) -> NonZeroU64 {
    NonZeroU64::MIN.saturating_add(number.saturating_sub(1))
}

/// Returns the run's own fields of `run` as its start writes them, changed at 1.
pub(super) fn pending(run: &str) -> PartText {
    part(
        &PartKind::RUN,
        "",
        1,
        &format!(r#"{{"run":"{run}","status":"pending"}}"#),
    )
}

/// Returns the run's own fields of the run `a`, with `status`, changed at `changed`.
pub(super) fn run_part(status: &str, changed: u64) -> PartText {
    part(
        &PartKind::RUN,
        "",
        changed,
        &format!(r#"{{"run":"a","status":"{status}","changed":{changed}}}"#),
    )
}

/// Returns a firing of `node` under `tag`, changed at `changed`, whose text says `changed` among characters past ASCII, a tab and a carriage return.
pub(super) fn firing(node: &str, tag: &str, changed: u64) -> PartText {
    part(
        &PartKind::FIRINGS,
        &format!("{node} {tag}"),
        changed,
        &format!("{{\"node\":\"{node}\",\t\"é\":\"𝄞\",\r\n\"changed\":{changed}}} "),
    )
}

/// Returns the token at the position `position`, added at `changed`, whose name is `t` and the position past 8: so the names of the tokens at 0 and 1, `t9` and `t10`, are in the other order than their places.
pub(super) fn token(position: u64, changed: u64) -> PartText {
    PartText {
        place: format!("{position:020}"),
        ..part(
            &PartKind::TOKENS,
            &format!("t{}", position + 9),
            changed,
            r#"{"payload":{"value":300}}"#,
        )
    }
}

/// Returns the token at the position `position`, as [`token`] does, named `name` in place of its own: a part that stands at another's place among its kind, told apart from it by its name alone.
pub(super) fn token_named(position: u64, name: &str, changed: u64) -> PartText {
    PartText {
        name: name.to_owned(),
        ..token(position, changed)
    }
}

/// Returns a part of a kind that no build names, whose text is no JSON, changed at `changed`: it has the name and the place of the run's own part, the empty text.
pub(super) fn made_up(changed: u64) -> PartText {
    PartText {
        kind: PartKind::new("made_up".to_owned()),
        ..part(&PartKind::RUN, "", changed, "\u{feff}not { JSON")
    }
}

/// Returns a part of `kind` named `name` and standing at `name`, changed at `changed`, written `text`.
fn part(kind: &PartKind, name: &str, changed: u64, text: &str) -> PartText {
    PartText {
        kind: kind.clone(),
        name: name.to_owned(),
        place: name.to_owned(),
        changed: numbered(changed),
        text: text.to_owned(),
    }
}
