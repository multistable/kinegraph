// SPDX-License-Identifier: Apache-2.0
//! The ids that the runner gives Temporal (Temporal runner §2, §4): a run's program's, made from the run's space and id, and an activity's, made from a key of the machine's, from a step's number and commands, or from a snapshot's number and a piece's. No id is a number that a library of Temporal's would count for itself.

use std::fmt;
use std::num::NonZeroU64;

use access::Space;
use runs::{Command, RunId};
use sha2::{Digest as _, Sha256};

/// The id of a run's program (Temporal runner §2): the space's name, `/` and the run's id, so that the runs of two spaces never meet, and a space's runs are found by the head of their ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramId(String);

impl ProgramId {
    /// Returns the id of the program of the run `run` of `space`.
    #[must_use]
    pub fn of(space: &Space, run: &RunId) -> Self {
        Self(format!("{}/{}", space.as_str(), run.0))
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
    /// Returns the id of the activity of a command whose key is `key`: the SHA-256 of the key's text, in lower-case hexadecimal, 64 digits, since a key may hold an id from outside the run, of any length, and Temporal's ids have a limit (Temporal runner §4).
    #[must_use]
    pub fn of_key(key: &str) -> Self {
        Self(hex(&Sha256::digest(key.as_bytes())))
    }

    /// Returns the id of the write of the record after the step numbered `step`, whose commands are `commands` in their order (Temporal runner §4, §8): `record/`, the step's number, `/`, and the first eight lower-case hexadecimal digits of the SHA-256 of the canonical form of the commands as one list, each as it is written as JSON. So a build that would issue a step's commands otherwise than a history holds makes another id (E1).
    ///
    /// # Panics
    ///
    /// Never. A command is written as JSON with no refusal: each of its maps is keyed by text, and each of its values is written as its type writes it, with no refusal of its own. And that JSON has a canonical form: only a number that no finite double holds has none ([`canonical::Unwritten`]), and only `serde_json`'s feature `arbitrary_precision`, which no build of kinegraph switches on, makes a value that holds one.
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "a command is written as JSON, which has a canonical form in every build"
    )]
    pub fn record_write(step: NonZeroU64, commands: &[Command]) -> Self {
        let written = serde_json::to_value(commands);
        let written = written.expect("a command is written as JSON with no refusal");
        let form = canonical::canonical(&written);
        let form = form.expect("a value holds no number that no finite double holds");
        let digest: [u8; 32] = Sha256::digest(&form).into();
        let [one, two, three, four, ..] = digest;
        Self(format!("record/{step}/{}", hex(&[one, two, three, four])))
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

/// Returns `bytes` in lower-case hexadecimal, two digits for each.
fn hex(bytes: &[u8]) -> String {
    (bytes.iter())
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .filter_map(|digit| char::from_digit(u32::from(digit), 16))
        .collect()
}
