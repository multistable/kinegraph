// SPDX-License-Identifier: Apache-2.0
//! How the suite holds what an adapter gave to a clause: a start's or a write's answer, a read, and what the suite expects, each compared whole, and the clause broken where it is not equal.

use access::Space;
use runs::RunId;
use runs::record::{PartText, RecordWrite};

use super::made::numbered;
use super::{Broken, Clause};
use crate::{KeptParts, KeptRuns, NotKept, NotRead};

/// Writes `made` of the run `of` in `space`, and holds that it was answered as `expected` says, at `clause`.
pub(super) async fn writes(
    adapter: &impl KeptRuns,
    (space, of): (&Space, &str),
    made: &RecordWrite,
    expected: Result<(), NotKept>,
    clause: Clause,
) -> Result<(), Broken> {
    keeps(
        adapter.write(space, &run(of), made).await,
        &expected,
        clause,
    )
}

/// Returns the run's id `name`.
pub(super) fn run(name: &str) -> RunId {
    RunId(name.to_owned())
}

/// Returns the record numbered `number` that holds `parts`, as [`KeptRuns::parts`] answers it.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a record is compared with what `parts` answers, which is none where no run is kept"
)]
pub(super) fn record(number: u64, parts: Vec<PartText>) -> Option<KeptParts> {
    Some(KeptParts {
        number: numbered(number),
        parts,
    })
}

/// Returns what was read, or how it was not read, as [`Broken::Unavailable`] or [`Broken::Unreadable`] at `clause`.
pub(super) fn read<T>(answer: Result<T, NotRead>, clause: Clause) -> Result<T, Broken> {
    answer.map_err(|not_read| match not_read {
        NotRead::Unavailable => Broken::Unavailable(clause),
        NotRead::Unreadable => Broken::Unreadable(clause),
    })
}

/// Holds that a start or a write was answered as `expected` says, at `clause`: [`NotKept::Unavailable`] and [`NotKept::Unreadable`] as how it broke, since the suite expects neither.
pub(super) fn keeps<T: PartialEq>(
    answer: Result<T, NotKept>,
    expected: &Result<T, NotKept>,
    clause: Clause,
) -> Result<(), Broken> {
    match answer {
        Err(NotKept::Unavailable) => Err(Broken::Unavailable(clause)),
        Err(NotKept::Unreadable) => Err(Broken::Unreadable(clause)),
        answered @ (Ok(_) | Err(NotKept::NoRun | NotKept::Ended)) => {
            same(&answered, expected, clause)
        }
    }
}

/// Returns `Ok(())` where the adapter answered `read` as the clause expects, or the clause broken.
pub(super) fn same<T: PartialEq>(read: &T, expected: &T, clause: Clause) -> Result<(), Broken> {
    if read == expected {
        Ok(())
    } else {
        Err(Broken::Unequal(clause))
    }
}
