// SPDX-License-Identifier: Apache-2.0
//! What the suite keeps: six starts of one workflow, five in one space and one in the other, taken at four instants of one day, of two revisions, each with its record's first write; the writes after it; and what the port is to read back of each start.

use std::num::NonZeroU64;

use access::Space;
use graphs::{Digest, Name, WorkflowName};
use kept_runs::KeptStart;
use runs::record::{PartKind, PartText, RecordWrite};
use runs::{Instant, RunId, Started};
use serde_json::json;

use crate::{Waiting, Written};

/// The starts that the suite keeps: at noon, half a second after it, so that the order of their instants is not that of their texts, at one o'clock and at two o'clock of one day.
pub(super) struct Starts {
    /// The run `a` in `space`, taken half a second after noon, of the one revision that no other start runs.
    pub(super) a: KeptStart,
    /// The run `b` in `space`, taken at noon: before `a`, whose id comes first, and whose instant's text comes first.
    pub(super) b: KeptStart,
    /// The run `a` in `other`, taken at one o'clock: another run than `a` in `space`.
    pub(super) other_a: KeptStart,
    /// The run `a-z` in `space`, taken at one o'clock, as `a` in `other` is: its id comes before `ab`'s byte by byte, and after it where `-` is skipped.
    pub(super) a_z: KeptStart,
    /// The run `ab` in `space`, taken at one o'clock.
    pub(super) ab: KeptStart,
    /// The run `d` in `space`, taken at two o'clock: after `a` in `other`, though its space comes first.
    pub(super) d: KeptStart,
}

impl Starts {
    /// Returns the starts in `space` and `other`, or none where a text of the suite's own is not the name, the digest or the instant that it is to be.
    pub(super) fn new(space: &Space, other: &Space) -> Option<Self> {
        let made = Made {
            workflow: WorkflowName::written("refunds")?,
            trigger: Name::written("by_hand")?,
        };
        let (one, another) = (digest("a")?, digest("b")?);
        let (noon, later) = (hour(12)?, written("2026-12-23T12:00:00.5Z")?);
        let (one_o_clock, two_o_clock) = (hour(13)?, hour(14)?);
        Some(Self {
            a: made.start((space, "a"), later, &one),
            b: made.start((space, "b"), noon, &another),
            other_a: made.start((other, "a"), one_o_clock, &another),
            a_z: made.start((space, "a-z"), one_o_clock, &another),
            ab: made.start((space, "ab"), one_o_clock, &another),
            d: made.start((space, "d"), two_o_clock, &another),
        })
    }
}

/// The workflow of every start, and its trigger.
struct Made {
    /// The workflow.
    workflow: WorkflowName,
    /// The trigger.
    trigger: Name,
}

impl Made {
    /// Returns a start with no key of the run `run` in `space`, taken at `at`, of `revision`, whose first write holds the run's own part as `pending`.
    fn start(&self, (space, run): (&Space, &str), at: Instant, revision: &Digest) -> KeptStart {
        let run = RunId(run.to_owned());
        let first = own(&run, 1, "pending");
        let event = json!({"order": &run.0});
        KeptStart {
            workflow: self.workflow.clone(),
            key: None,
            revision: revision.clone(),
            started: Started {
                run,
                trigger: self.trigger.clone(),
                input: event.clone(),
                event,
                space: space.clone(),
            },
            at,
            record: RecordWrite {
                number: NonZeroU64::MIN,
                parts: vec![first],
                ends: false,
            },
        }
    }
}

/// Returns what the port is to read back of `start`: its `started`, its instant and its revision's digest.
pub(super) fn written_of(start: &KeptStart) -> Written {
    Written {
        started: start.started.clone(),
        at: start.at,
        revision: start.revision.clone(),
    }
}

/// Returns what the port is to list of `start` while it waits: its space, its run and its instant.
pub(super) fn waiting_of(start: &KeptStart) -> Waiting {
    Waiting {
        space: start.started.space.clone(),
        run: start.started.run.clone(),
        at: start.at,
    }
}

/// Returns the write numbered `number` of `run`'s record, which does not end the run.
pub(super) fn next(run: &RunId, number: u64) -> RecordWrite {
    RecordWrite {
        number: numbered(number),
        parts: vec![own(run, number, "running")],
        ends: false,
    }
}

/// Returns the write numbered `number` of `run`'s record, which ends the run.
pub(super) fn end(run: &RunId, number: u64) -> RecordWrite {
    RecordWrite {
        number: numbered(number),
        parts: vec![own(run, number, "completed")],
        ends: true,
    }
}

/// Returns the run's own fields of `run` with `status`, changed at `changed`.
fn own(run: &RunId, changed: u64, status: &str) -> PartText {
    PartText {
        kind: PartKind::RUN,
        name: String::new(),
        place: String::new(),
        changed: numbered(changed),
        text: format!(r#"{{"run":"{}","status":"{status}"}}"#, run.0),
    }
}

/// Returns the record's number `number`, from 1.
fn numbered(number: u64) -> NonZeroU64 {
    NonZeroU64::MIN.saturating_add(number.saturating_sub(1))
}

/// Returns the digest whose 64 hexadecimal digits are each `digit`.
fn digest(digit: &str) -> Option<Digest> {
    let written = format!("sha256:{}", digit.repeat(64));
    written.parse().ok()
}

/// Returns the instant at `clock` o'clock on the suite's day.
fn hour(clock: u8) -> Option<Instant> {
    written(&format!("2026-12-23T{clock}:00:00Z"))
}

/// Returns the instant that `text` writes.
fn written(text: &str) -> Option<Instant> {
    text.parse().ok()
}

/// Returns what the starts that wait are ordered by: their instants, compared as instants, then their spaces, then their runs' ids, the two compared byte by byte.
pub(super) fn order(waiting: &Waiting) -> (Instant, Space, RunId) {
    (waiting.at, waiting.space.clone(), waiting.run.clone())
}
