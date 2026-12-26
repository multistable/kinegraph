// SPDX-License-Identifier: Apache-2.0
//! The suite that each adapter of the port passes: a start is read back as it was kept, in its space alone, until the write that ends its run; and a start waits for a program while its run's record is the one written with it, of every space in one list, in the order of the instants at which the starts were taken, compared as instants, then of their spaces, then of their runs' ids, the two compared byte by byte.
//!
//! It keeps its starts and writes their records through `KeptRuns`, as a runner does, and reads them back through [`KeptStarts`]. Its instants are its own, and it reads no clock. The store holds every start that an earlier clause kept, and the suite compares each list of the starts that wait whole.

mod made;

use access::Space;
use kept_runs::{Keep, KeptRuns, KeptStart, NotKept};
use runs::RunId;
use runs::record::RecordWrite;

use self::made::{Starts, end, next, waiting_of, written_of};
use crate::{KeptStarts, NotRead};

/// A clause of the port, in the order in which [`suite`] holds an adapter to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// A start kept through `KeptRuns` is read back as it was kept: its `started`, the instant at which it was taken, and its revision's digest.
    Written,
    /// A run that the space does not keep is read as none, one that another space keeps among them.
    Absent,
    /// The starts whose runs' records are the ones written with them wait, of every space, in the order of the instants at which they were taken, compared as instants and not as their texts; a start waits no longer once a write numbered past its record's is kept, and is read back still; and a start of a run whose id another space keeps, written past its first record, waits by its own record.
    Waiting,
    /// After the write that ends its run, a start is read as none, and does not wait; and a start of the other space waits on.
    Ended,
    /// The starts that wait at one instant are in the order of their spaces, then of their runs' ids, each compared byte by byte, and a later start comes after them, whatever its space; and a run is read back in its space alone: one of the same id in another space is another run.
    Spaces,
}

/// Why [`suite`] does not pass: how an adapter breaks a clause of the port, in the state that the suite arranged; or, at the first clause, that a text of the suite's own is not what it is to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// It answered that it is unavailable, though what it keeps was arranged to answer.
    Unavailable(Clause),
    /// It answered that what it keeps cannot be read, though the suite kept only what can be.
    Unreadable(Clause),
    /// What it gave is not equal to what the clause says (foundations §3); or a text of the suite's own is not the name, the digest or the instant that it is to be, or the two spaces that it is handed are named otherwise than [`suite`] asks, which the suite finds before it asks the adapter anything.
    Unequal(Clause),
}

/// Holds an adapter of both ports to each clause, in order, and returns why it does not pass at the first clause where it does not.
///
/// The adapter is handed empty, and `space` and `other` are two spaces of it, named so that the one that comes first byte by byte comes last with each `-` left out, such as `team-b` and `teama`, so that an adapter that orders spaces otherwise than byte by byte is told apart: the suite refuses two others before it asks the adapter anything. Of the two, it takes as its first the one whose name comes first byte by byte, whichever order they are handed in. It keeps five starts in the first space and one in the other, of a run whose id the first keeps too, taken at noon, half a second after it, one o'clock and two o'clock of one day; and writes four records' writes in the first space, two of which end their runs.
///
/// # Errors
///
/// Returns [`Broken`] at the first clause that the adapter breaks, or [`Broken::Unequal`] at [`Clause::Written`] where `space` and `other` are named otherwise, or where the suite cannot make its own names, digests or instants from its texts.
pub async fn suite<A: KeptRuns + KeptStarts>(
    adapter: &A,
    space: &Space,
    other: &Space,
) -> Result<(), Broken> {
    let (space, other) = if space <= other {
        (space, other)
    } else {
        (other, space)
    };
    let hyphenless = |space: &Space| space.as_str().replace('-', "");
    if hyphenless(space) <= hyphenless(other) {
        return Err(Broken::Unequal(Clause::Written));
    }
    let Some(starts) = Starts::new(space, other) else {
        return Err(Broken::Unequal(Clause::Written));
    };
    read_back(adapter, space, &starts).await?;
    absent(adapter, space, other, &starts).await?;
    waiting(adapter, space, other, &starts).await?;
    ended(adapter, space, &starts).await?;
    spaces(adapter, space, other, &starts).await
}

/// Keeps the starts of `b` and then of `a` in `space`, and holds that each is read back as it was kept, to [`Clause::Written`].
async fn read_back<A: KeptRuns + KeptStarts>(
    adapter: &A,
    space: &Space,
    starts: &Starts,
) -> Result<(), Broken> {
    let clause = Clause::Written;
    for start in [&starts.b, &starts.a] {
        started(adapter, space, start, clause).await?;
        let found = read(adapter.written(space, &start.started.run).await, clause)?;
        same(&found, &Some(written_of(start)), clause)?;
    }
    Ok(())
}

/// Holds that `ab`, which the suite keeps in `space` at [`Clause::Spaces`], and `a` in `other`, which the suite keeps there at [`Clause::Waiting`], are read as none, to [`Clause::Absent`].
async fn absent(
    adapter: &impl KeptStarts,
    space: &Space,
    other: &Space,
    starts: &Starts,
) -> Result<(), Broken> {
    let clause = Clause::Absent;
    let never = read(adapter.written(space, &starts.ab.started.run).await, clause)?;
    let elsewhere = read(adapter.written(other, &starts.a.started.run).await, clause)?;
    same(&(never, elsewhere), &(None, None), clause)
}

/// Holds that `b` and `a` wait, `b` first; that after the write numbered 2 of `a`'s record, `a` waits no longer, and `a` in `other`, kept then, waits after `b`; that the write numbered 3 leaves the two lists as they were; and that `a` is read back still, to [`Clause::Waiting`].
async fn waiting<A: KeptRuns + KeptStarts>(
    adapter: &A,
    space: &Space,
    other: &Space,
    starts: &Starts,
) -> Result<(), Broken> {
    let clause = Clause::Waiting;
    let a = &starts.a.started.run;
    waits(adapter, &[&starts.b, &starts.a], clause).await?;
    writes(adapter, (space, a), &next(a, 2), clause).await?;
    started(adapter, other, &starts.other_a, clause).await?;
    waits(adapter, &[&starts.b, &starts.other_a], clause).await?;
    writes(adapter, (space, a), &next(a, 3), clause).await?;
    waits(adapter, &[&starts.b, &starts.other_a], clause).await?;
    let found = read(adapter.written(space, a).await, clause)?;
    same(&found, &Some(written_of(&starts.a)), clause)
}

/// Ends `b`, which waits, by its record's write numbered 2, and `a`, which does not, by its write numbered 4, and holds that neither is read back nor waits, and that `a` in `other` waits on, to [`Clause::Ended`].
async fn ended<A: KeptRuns + KeptStarts>(
    adapter: &A,
    space: &Space,
    starts: &Starts,
) -> Result<(), Broken> {
    let clause = Clause::Ended;
    let (a, b) = (&starts.a.started.run, &starts.b.started.run);
    writes(adapter, (space, b), &end(b, 2), clause).await?;
    writes(adapter, (space, a), &end(a, 4), clause).await?;
    for run in [a, b] {
        let found = read(adapter.written(space, run).await, clause)?;
        same(&found, &None, clause)?;
    }
    waits(adapter, &[&starts.other_a], clause).await
}

/// Keeps `ab`, `a-z` and `d` in `space`, in that order, which is not their runs' ids' order, so that an adapter that lists them in the order in which it keeps them breaks the clause; and holds that `a` in `other` is read back as its own start while `a` in `space` is not, and that the four wait in one list: `a-z`, `ab` and `a` in `other`, taken at one instant, by their spaces and then their runs' ids byte by byte, and `d`, taken later, after them, to [`Clause::Spaces`].
async fn spaces<A: KeptRuns + KeptStarts>(
    adapter: &A,
    space: &Space,
    other: &Space,
    starts: &Starts,
) -> Result<(), Broken> {
    let clause = Clause::Spaces;
    for start in [&starts.ab, &starts.a_z, &starts.d] {
        started(adapter, space, start, clause).await?;
    }
    let a = &starts.a.started.run;
    let theirs = read(adapter.written(other, a).await, clause)?;
    let ours = read(adapter.written(space, a).await, clause)?;
    same(
        &(theirs, ours),
        &(Some(written_of(&starts.other_a)), None),
        clause,
    )?;
    let all = [&starts.a_z, &starts.ab, &starts.other_a, &starts.d];
    waits(adapter, &all, clause).await
}

/// Keeps `start` in `space`, and holds that it was kept, at `clause`.
async fn started(
    adapter: &impl KeptRuns,
    space: &Space,
    start: &KeptStart,
    clause: Clause,
) -> Result<(), Broken> {
    kept(adapter.start(space, start).await, &Keep::Kept, clause)
}

/// Writes `write` of the run `run` in `space`, and holds that it was kept, at `clause`.
async fn writes(
    adapter: &impl KeptRuns,
    (space, run): (&Space, &RunId),
    write: &RecordWrite,
    clause: Clause,
) -> Result<(), Broken> {
    kept(adapter.write(space, run, write).await, &(), clause)
}

/// Holds that the starts that wait are those of `starts`, in their order, which is that of the instants at which they were taken, then of their spaces, then of their runs' ids, at `clause`.
async fn waits(
    adapter: &impl KeptStarts,
    starts: &[&KeptStart],
    clause: Clause,
) -> Result<(), Broken> {
    let expected: Vec<_> = starts.iter().copied().map(waiting_of).collect();
    let found = read(adapter.waiting().await, clause)?;
    same(&found, &expected, clause)
}

/// Holds that a start or a write was answered as kept, with `expected`, at `clause`: [`NotKept::Unavailable`] and [`NotKept::Unreadable`] as how it broke, and a refusal as what is not equal.
fn kept<T: PartialEq>(
    answer: Result<T, NotKept>,
    expected: &T,
    clause: Clause,
) -> Result<(), Broken> {
    match answer {
        Ok(answered) => same(&answered, expected, clause),
        Err(NotKept::Unavailable) => Err(Broken::Unavailable(clause)),
        Err(NotKept::Unreadable) => Err(Broken::Unreadable(clause)),
        Err(NotKept::NoRun | NotKept::Ended) => Err(Broken::Unequal(clause)),
    }
}

/// Returns what was read, or how it was not read, as [`Broken::Unavailable`] or [`Broken::Unreadable`] at `clause`.
fn read<T>(answer: Result<T, NotRead>, clause: Clause) -> Result<T, Broken> {
    answer.map_err(|not_read| match not_read {
        NotRead::Unavailable => Broken::Unavailable(clause),
        NotRead::Unreadable => Broken::Unreadable(clause),
    })
}

/// Returns `Ok(())` where the adapter gave what the clause expects, or the clause broken.
fn same<T: PartialEq>(found: &T, expected: &T, clause: Clause) -> Result<(), Broken> {
    if found == expected {
        Ok(())
    } else {
        Err(Broken::Unequal(clause))
    }
}
