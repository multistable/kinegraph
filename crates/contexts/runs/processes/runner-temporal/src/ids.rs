// SPDX-License-Identifier: Apache-2.0
//! The ids that the runner gives Temporal (Temporal runner §2, §4, §6): a run's program's, made from the run's space and id; a mounted process's program's, made from the run's program's and its job's key; and an activity's, made from a key of the machine's, from a step's number and commands, or from a snapshot's number and a piece's. No id is a number that a library of Temporal's would count for itself.

use std::fmt;
use std::num::NonZeroU64;

use access::Space;
use runs::{Command, JobKey, RunId};

/// The id of a program: of a run's (Temporal runner §2), the space's name, `/` and the run's id, so that the runs of two spaces never meet, and a space's runs are found by the head of their ids; and of a mounted process's (Temporal runner §6), the id of its run's program, `/` and its job's key as it is hashed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramId(String);

impl ProgramId {
    /// Returns the id of the program of the run `run` of `space`.
    #[must_use]
    pub fn of(space: &Space, run: &RunId) -> Self {
        Self(format!("{}/{}", space.as_str(), run.0))
    }

    /// Returns the id of the program of the mounted process whose job's key is `job`, of the run `run` of `space`: the id of the run's program, `/`, and the key's text as [`runs::hashed`] writes it, its SHA-256 in lower-case hexadecimal, 64 digits, as an activity's id writes a key ([`ActivityId::of_key`]) and for its reason.
    #[must_use]
    pub fn mounted(space: &Space, run: &RunId, job: &JobKey) -> Self {
        Self(format!(
            "{}/{}",
            Self::of(space, run).0,
            runs::hashed(&job.0)
        ))
    }

    /// Returns the id as it is given to Temporal.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProgramId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The id of an activity (Temporal runner §4, §7, §8): of a command's, its key; of a write of the record, the step's number and a digest of the step's commands; of a write or a reading of a snapshot's piece, the snapshot's number and the piece's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityId(String);

impl ActivityId {
    /// Returns the id of the activity of a command whose key is `key`: the key's text as [`runs::hashed`] writes it, its SHA-256 in lower-case hexadecimal, 64 digits, since a key may hold an id from outside the run, of any length, and Temporal's ids have a limit (Temporal runner §4).
    #[must_use]
    pub fn of_key(key: &str) -> Self {
        Self(runs::hashed(key))
    }

    /// Returns the id of the write of the record after the step numbered `step`, whose commands are `commands` in their order (Temporal runner §4, §8): `record/`, the step's number, `/`, and the digits of [`check::digest`] of the commands as one list, each as it is written as JSON, which are the SHA-256 of its canonical form in lower-case hexadecimal, 64 digits. So a build that would issue a step's commands otherwise than a history holds makes another id (E1).
    ///
    /// A step's commands nest within what [`check::digest`] asks of its callers: each value that a command carries is held to 128 levels where it enters (types §2.5, bounds §1), a node's configuration after its reads are resolved among them, and the commands add three levels at the most around such a value: the list of a step's commands, a `finish`, and the `ended` that holds its output, where a `run` adds two, the list and itself; far below the thousands at which the canonical form's writer ends the process.
    ///
    /// # Panics
    ///
    /// Never: a command is written as JSON with no refusal, since each of its maps is keyed by text, and each of its values is written as its type writes it, with no refusal of its own.
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "a command is written as JSON with no refusal in every build"
    )]
    pub fn record_write(step: NonZeroU64, commands: &[Command]) -> Self {
        let written = serde_json::to_value(commands);
        let written = written.expect("a command is written as JSON with no refusal");
        Self(format!(
            "record/{step}/{}",
            check::digest(&written).digits()
        ))
    }

    /// Returns the id of the reading of a run's written start, which its program asks for first, once in each run: `start-read`.
    #[must_use]
    pub fn start_read() -> Self {
        Self("start-read".to_owned())
    }

    /// Returns the id of the write of the piece numbered `piece` of the snapshot numbered `snapshot` (Temporal runner §4, §7): `snapshot/`, the snapshot's number, `/` and the piece's number.
    #[must_use]
    pub fn piece_write(snapshot: NonZeroU64, piece: NonZeroU64) -> Self {
        Self(format!("snapshot/{snapshot}/{piece}"))
    }

    /// Returns the id of the reading of the piece numbered `piece` of the snapshot numbered `snapshot` (Temporal runner §4, §7): `snapshot-read/`, the snapshot's number, `/` and the piece's number.
    #[must_use]
    pub fn piece_read(snapshot: NonZeroU64, piece: NonZeroU64) -> Self {
        Self(format!("snapshot-read/{snapshot}/{piece}"))
    }

    /// Returns the id as it is given to Temporal.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ActivityId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
