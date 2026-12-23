// SPDX-License-Identifier: Apache-2.0
//! The suite that each adapter of the port passes: a key names one run of its workflow in its space, of any length; a record is read back as its parts' texts were written, byte for byte and in their order, whole or after a number; a write is ordered, and none is kept past the one that ends a run; and what is kept in one space is not in another.

mod made;

use access::Space;
use runs::RunId;
use runs::record::{PartText, RecordWrite};

use self::made::{
    Made, end, firing, made_up, numbered, pending, run_part, token, token_named, write,
};
use crate::{Keep, KeptParts, KeptRuns, NotKept, NotRead};

/// A clause of the port, in the order in which [`suite`] holds an adapter to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// A space in which nothing was kept names no run by a key, and holds no record.
    Empty,
    /// A start with a key is kept, the key names its run, and its record is its first write.
    Kept,
    /// A start whose key names a run of its workflow in its space is answered with that run, and nothing of it is kept (starts §3).
    Named,
    /// A key names a run of one workflow in one space: the same key keeps a start of another workflow, and one in another space.
    Apart,
    /// Starts with no key are each kept: no key is a key.
    NoKey,
    /// A key of 100,000 characters is kept, and names its run, and the same key with a character less names none.
    LongKey,
    /// A record is read back as its parts' texts were written, byte for byte, in the order of their kinds, and then of their places, and then of their names, each compared byte by byte, whatever the order in which they were written.
    ReadBack,
    /// What changed after a number is each part whose `changed` is greater than it, with the record's number; after the record's number, or past it, no part.
    Update,
    /// A write that arrives after a later one changes nothing, whatever it carries, and the number never goes down; a write that arrives twice changes nothing.
    Ordered,
    /// A write after one that was lost keeps each part that it carries, those that the lost write changed among them.
    Lost,
    /// A part of a kind that no build names is kept under its kind and its name, beside a part of another kind that has the same name, and read back in its order, as any other.
    UnknownPart,
    /// After the write that ends the run, a write numbered past it is refused and keeps nothing, one that is not changes nothing, and the start's key still names the run (law R4).
    Ended,
    /// A start of a run that the space keeps already keeps nothing, and is answered [`NotKept::Unavailable`]: the record is as it was, its number too (law R1).
    Again,
    /// A write of a run that is not kept in the space is refused, and keeps nothing.
    NoRun,
    /// A run is kept in its space alone: one of the same id in another space is another run.
    Spaces,
}

/// Why [`suite`] does not pass: how an adapter breaks a clause of the port, in the state that the suite arranged; or, at the first clause, that a text of the suite's own is not what it is to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// It answered that it is unavailable, though what it keeps was arranged to answer.
    Unavailable(Clause),
    /// It answered that what it keeps cannot be read, though the suite kept only what can be.
    Unreadable(Clause),
    /// What it gave is not equal to what the clause says (foundations §3); or a text of the suite's own is not the name, the key, the digest or the instant that it is to be, which the suite finds before it asks the adapter anything.
    Unequal(Clause),
}

/// Holds an adapter to each clause of the port, in order, and returns why it does not pass at the first clause where it does not.
///
/// The adapter is handed empty, and `space` and `other` are two spaces of it. The suite asks eight starts in `space`, two of them of the run `a`, and eleven writes of `a` there; then a write of a run never kept, and in `other` two starts, one of a run `a` too, and two writes of that run, the first before its start.
///
/// # Errors
///
/// Returns [`Broken`] at the first clause that the adapter breaks, or [`Broken::Unequal`] at [`Clause::Empty`] where the suite cannot make its own names, keys, digest or instant from its texts.
pub async fn suite(adapter: &impl KeptRuns, space: &Space, other: &Space) -> Result<(), Broken> {
    let Some(made) = Made::new() else {
        return Err(Broken::Unequal(Clause::Empty));
    };
    empty(adapter, space, &made).await?;
    kept(adapter, space, &made).await?;
    apart(adapter, space, other, &made).await?;
    no_key(adapter, space, &made).await?;
    read_back(adapter, space).await?;
    ordered(adapter, space).await?;
    unknown_part(adapter, space).await?;
    ended(adapter, space, &made).await?;
    again(adapter, space, &made).await?;
    no_run(adapter, space, other).await?;
    spaces(adapter, space, other, &made).await
}

/// Holds that `space` is empty to [`Clause::Empty`].
async fn empty(adapter: &impl KeptRuns, space: &Space, made: &Made) -> Result<(), Broken> {
    let clause = Clause::Empty;
    let named = read(adapter.named(space, &made.refunds, &made.key).await, clause)?;
    let parts = read(adapter.parts(space, &run("a"), None).await, clause)?;
    same(&(named, parts), &(None, None), clause)
}

/// Holds the start of the run `a` to [`Clause::Kept`], and a start with its key to [`Clause::Named`].
async fn kept(adapter: &impl KeptRuns, space: &Space, made: &Made) -> Result<(), Broken> {
    let first = made.start(space, "a", &made.refunds, Some(&made.key));
    keeps(
        adapter.start(space, &first).await,
        &Ok(Keep::Kept),
        Clause::Kept,
    )?;
    let named = read(
        adapter.named(space, &made.refunds, &made.key).await,
        Clause::Kept,
    )?;
    let parts = read(adapter.parts(space, &run("a"), None).await, Clause::Kept)?;
    same(
        &(named, parts),
        &(Some(run("a")), record(1, vec![pending("a")])),
        Clause::Kept,
    )?;

    let again = made.start(space, "b", &made.refunds, Some(&made.key));
    let answer = adapter.start(space, &again).await;
    keeps(answer, &Ok(Keep::Named(run("a"))), Clause::Named)?;
    let theirs = read(adapter.parts(space, &run("b"), None).await, Clause::Named)?;
    let first = read(adapter.parts(space, &run("a"), None).await, Clause::Named)?;
    same(
        &(theirs, first),
        &(None, record(1, vec![pending("a")])),
        Clause::Named,
    )
}

/// Holds starts with `a`'s key of another workflow, and in `other`, to [`Clause::Apart`].
async fn apart(
    adapter: &impl KeptRuns,
    space: &Space,
    other: &Space,
    made: &Made,
) -> Result<(), Broken> {
    let clause = Clause::Apart;
    let orders = made.start(space, "c", &made.orders, Some(&made.key));
    keeps(adapter.start(space, &orders).await, &Ok(Keep::Kept), clause)?;
    let elsewhere = made.start(other, "d", &made.refunds, Some(&made.key));
    keeps(
        adapter.start(other, &elsewhere).await,
        &Ok(Keep::Kept),
        clause,
    )?;
    let named = [
        adapter.named(space, &made.refunds, &made.key).await,
        adapter.named(space, &made.orders, &made.key).await,
        adapter.named(other, &made.refunds, &made.key).await,
        adapter.named(other, &made.orders, &made.key).await,
    ];
    let named: Vec<_> = (named.into_iter())
        .map(|answer| read(answer, clause))
        .collect::<Result<_, _>>()?;
    same(
        &named,
        &vec![Some(run("a")), Some(run("c")), Some(run("d")), None],
        clause,
    )
}

/// Holds two starts with no key to [`Clause::NoKey`], and one with a long key to [`Clause::LongKey`].
async fn no_key(adapter: &impl KeptRuns, space: &Space, made: &Made) -> Result<(), Broken> {
    for name in ["e", "f"] {
        let start = made.start(space, name, &made.refunds, None);
        keeps(
            adapter.start(space, &start).await,
            &Ok(Keep::Kept),
            Clause::NoKey,
        )?;
        let parts = read(adapter.parts(space, &run(name), None).await, Clause::NoKey)?;
        same(&parts, &record(1, vec![pending(name)]), Clause::NoKey)?;
    }

    let clause = Clause::LongKey;
    let long = made.start(space, "g", &made.refunds, Some(&made.long));
    keeps(adapter.start(space, &long).await, &Ok(Keep::Kept), clause)?;
    let named = read(
        adapter.named(space, &made.refunds, &made.long).await,
        clause,
    )?;
    let shorter = read(
        adapter.named(space, &made.refunds, &made.shorter).await,
        clause,
    )?;
    same(&(named, shorter), &(Some(run("g")), None), clause)
}

/// Returns the two tokens at the first place, `t1` and `t9`, each added at 2, in their order.
fn first_place() -> [PartText; 2] {
    [token_named(0, "t1", 2), token(0, 2)]
}

/// Returns the parts of `a` after the write numbered 2, in their order.
fn second() -> Vec<PartText> {
    let mut parts = vec![
        firing("a", "[0]", 2),
        firing("a", "[]", 2),
        firing("a-b", "[]", 2),
        firing("b", "[]", 2),
        run_part("running", 2),
    ];
    parts.extend(first_place());
    parts
}

/// Holds the write numbered 2 of `a`, its parts out of their order, kinds among each other and parts within each kind, two of one kind at one place among them, to [`Clause::ReadBack`], and the write numbered 3 and what changed after each number to [`Clause::Update`].
async fn read_back(adapter: &impl KeptRuns, space: &Space) -> Result<(), Broken> {
    let [t1, t9] = first_place();
    let given = vec![
        firing("b", "[]", 2),
        t9,
        run_part("running", 2),
        firing("a", "[]", 2),
        t1,
        firing("a-b", "[]", 2),
        firing("a", "[0]", 2),
    ];
    writes(
        adapter,
        (space, "a"),
        &write(2, given),
        Ok(()),
        Clause::ReadBack,
    )
    .await?;
    let parts = read(
        adapter.parts(space, &run("a"), None).await,
        Clause::ReadBack,
    )?;
    same(&parts, &record(2, second()), Clause::ReadBack)?;

    let clause = Clause::Update;
    let after_first = read(
        adapter.parts(space, &run("a"), Some(numbered(1))).await,
        clause,
    )?;
    same(&after_first, &record(2, second()), clause)?;
    let third = write(3, vec![firing("a", "[]", 3)]);
    writes(adapter, (space, "a"), &third, Ok(()), clause).await?;
    let mut updates = Vec::new();
    for after in [2, 3, 9] {
        updates.push(read(
            adapter.parts(space, &run("a"), Some(numbered(after))).await,
            clause,
        )?);
    }
    same(
        &updates,
        &vec![
            record(3, vec![firing("a", "[]", 3)]),
            record(3, Vec::new()),
            record(3, Vec::new()),
        ],
        clause,
    )
}

/// Returns the parts of `a` after the write numbered 5 and the late one numbered 4, which keeps nothing, in their order, with the run's own fields and the tokens that `tail` gives.
fn fifth(tail: Vec<PartText>) -> Vec<PartText> {
    let mut parts = vec![
        firing("a", "[0]", 2),
        firing("a", "[]", 3),
        firing("a-b", "[]", 2),
        firing("b", "[]", 5),
    ];
    parts.extend(tail);
    parts
}

/// Holds the write numbered 5 of `a`, then 4, which carries a part that 5 does not, then 5 again, to [`Clause::Ordered`], and 7 after a 6 that was lost to [`Clause::Lost`]. The writes but the late one are those that a runner makes, each with the parts changed after the last write that it knows was made.
async fn ordered(adapter: &impl KeptRuns, space: &Space) -> Result<(), Broken> {
    let clause = Clause::Ordered;
    let five = write(5, vec![firing("b", "[]", 5), run_part("running", 5)]);
    let four = write(
        4,
        vec![
            firing("b", "[]", 4),
            firing("c", "[]", 4),
            run_part("running", 4),
        ],
    );
    let fifth_whole = record(
        5,
        fifth(with_first_place(run_part("running", 5), Vec::new())),
    );
    writes(adapter, (space, "a"), &five, Ok(()), clause).await?;
    for late in [&four, &five] {
        writes(adapter, (space, "a"), late, Ok(()), clause).await?;
        let whole = read(adapter.parts(space, &run("a"), None).await, clause)?;
        same(&whole, &fifth_whole, clause)?;
    }
    let after = read(
        adapter.parts(space, &run("a"), Some(numbered(3))).await,
        clause,
    )?;
    same(
        &after,
        &record(5, vec![firing("b", "[]", 5), run_part("running", 5)]),
        clause,
    )?;

    let clause = Clause::Lost;
    let seven = write(7, vec![token(1, 6), run_part("running", 7)]);
    writes(adapter, (space, "a"), &seven, Ok(()), clause).await?;
    let whole = read(adapter.parts(space, &run("a"), None).await, clause)?;
    let after = read(
        adapter.parts(space, &run("a"), Some(numbered(5))).await,
        clause,
    )?;
    same(
        &(whole, after),
        &(
            record(
                7,
                fifth(with_first_place(run_part("running", 7), vec![token(1, 6)])),
            ),
            record(7, vec![run_part("running", 7), token(1, 6)]),
        ),
        clause,
    )
}

/// Returns `run`, then the two tokens at the first place, then `later`.
fn with_first_place(run: PartText, later: Vec<PartText>) -> Vec<PartText> {
    let mut parts = vec![run];
    parts.extend(first_place());
    parts.extend(later);
    parts
}

/// Returns the parts of `a` after the write numbered 8, in their order, with the run's own fields `run`.
fn eighth(run: PartText) -> Vec<PartText> {
    let mut parts = fifth(Vec::new());
    parts.push(made_up(8));
    parts.extend(with_first_place(run, vec![token(1, 6)]));
    parts
}

/// Holds the write numbered 8 of `a`, of a part of a kind that no build names, with the name of the run's own part, to [`Clause::UnknownPart`].
async fn unknown_part(adapter: &impl KeptRuns, space: &Space) -> Result<(), Broken> {
    let clause = Clause::UnknownPart;
    writes(
        adapter,
        (space, "a"),
        &write(8, vec![made_up(8)]),
        Ok(()),
        clause,
    )
    .await?;
    let whole = read(adapter.parts(space, &run("a"), None).await, clause)?;
    let after = read(
        adapter.parts(space, &run("a"), Some(numbered(7))).await,
        clause,
    )?;
    same(
        &(whole, after),
        &(
            record(8, eighth(run_part("running", 7))),
            record(8, vec![made_up(8)]),
        ),
        clause,
    )
}

/// Holds the write numbered 9 that ends `a`, and the writes and the start after it, to [`Clause::Ended`].
async fn ended(adapter: &impl KeptRuns, space: &Space, made: &Made) -> Result<(), Broken> {
    let clause = Clause::Ended;
    let ending = end(9, vec![run_part("completed", 9)]);
    writes(adapter, (space, "a"), &ending, Ok(()), clause).await?;
    let past = write(10, vec![firing("d", "[]", 10)]);
    writes(adapter, (space, "a"), &past, Err(NotKept::Ended), clause).await?;
    let again = end(9, vec![run_part("cancelled", 9)]);
    writes(adapter, (space, "a"), &again, Ok(()), clause).await?;
    let late = write(6, vec![firing("z", "[]", 6)]);
    writes(adapter, (space, "a"), &late, Ok(()), clause).await?;
    let start = made.start(space, "h", &made.refunds, Some(&made.key));
    keeps(
        adapter.start(space, &start).await,
        &Ok(Keep::Named(run("a"))),
        clause,
    )?;
    let named = read(adapter.named(space, &made.refunds, &made.key).await, clause)?;
    let whole = read(adapter.parts(space, &run("a"), None).await, clause)?;
    same(
        &(named, whole),
        &(Some(run("a")), record(9, eighth(run_part("completed", 9)))),
        clause,
    )
}

/// Holds a start of `a` again, with no key, after its writes, to [`Clause::Again`].
async fn again(adapter: &impl KeptRuns, space: &Space, made: &Made) -> Result<(), Broken> {
    let clause = Clause::Again;
    let start = made.start(space, "a", &made.refunds, None);
    match adapter.start(space, &start).await {
        Err(NotKept::Unavailable) => {}
        Err(NotKept::Unreadable) => return Err(Broken::Unreadable(clause)),
        Ok(_) | Err(NotKept::NoRun | NotKept::Ended) => return Err(Broken::Unequal(clause)),
    }
    let whole = read(adapter.parts(space, &run("a"), None).await, clause)?;
    same(&whole, &record(9, eighth(run_part("completed", 9))), clause)
}

/// Holds writes of a run never kept, and of `a` in `other`, to [`Clause::NoRun`].
async fn no_run(adapter: &impl KeptRuns, space: &Space, other: &Space) -> Result<(), Broken> {
    let clause = Clause::NoRun;
    let made = write(2, vec![firing("x", "[]", 2)]);
    writes(
        adapter,
        (space, "never"),
        &made,
        Err(NotKept::NoRun),
        clause,
    )
    .await?;
    let never = read(adapter.parts(space, &run("never"), None).await, clause)?;
    let refused = adapter.write(other, &run("a"), &made).await;
    let there = read(adapter.parts(other, &run("a"), None).await, clause)?;
    same(
        &(never, refused, there),
        &(None, Err(NotKept::NoRun), None),
        clause,
    )
}

/// Holds a start and a write in `other` of a run of `a`'s id to [`Clause::Spaces`].
async fn spaces(
    adapter: &impl KeptRuns,
    space: &Space,
    other: &Space,
    made: &Made,
) -> Result<(), Broken> {
    let clause = Clause::Spaces;
    let start = made.start(other, "a", &made.refunds, None);
    keeps(adapter.start(other, &start).await, &Ok(Keep::Kept), clause)?;
    let written = write(2, vec![firing("x", "[]", 2)]);
    writes(adapter, (other, "a"), &written, Ok(()), clause).await?;
    let there = read(adapter.parts(other, &run("a"), None).await, clause)?;
    let here = read(adapter.parts(space, &run("a"), None).await, clause)?;
    same(
        &(there, here),
        &(
            record(2, vec![firing("x", "[]", 2), pending("a")]),
            record(9, eighth(run_part("completed", 9))),
        ),
        clause,
    )
}

/// Writes `made` of the run `of` in `space`, and holds that it was answered as `expected` says, at `clause`.
async fn writes(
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
fn run(name: &str) -> RunId {
    RunId(name.to_owned())
}

/// Returns the record numbered `number` that holds `parts`, as [`KeptRuns::parts`] answers it.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a record is compared with what `parts` answers, which is none where no run is kept"
)]
fn record(number: u64, parts: Vec<PartText>) -> Option<KeptParts> {
    Some(KeptParts {
        number: numbered(number),
        parts,
    })
}

/// Returns what was read, or how it was not read, as [`Broken::Unavailable`] or [`Broken::Unreadable`] at `clause`.
fn read<T>(answer: Result<T, NotRead>, clause: Clause) -> Result<T, Broken> {
    answer.map_err(|not_read| match not_read {
        NotRead::Unavailable => Broken::Unavailable(clause),
        NotRead::Unreadable => Broken::Unreadable(clause),
    })
}

/// Holds that a start or a write was answered as `expected` says, at `clause`: [`NotKept::Unavailable`] and [`NotKept::Unreadable`] as how it broke, since the suite expects neither.
fn keeps<T: PartialEq>(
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
fn same<T: PartialEq>(read: &T, expected: &T, clause: Clause) -> Result<(), Broken> {
    if read == expected {
        Ok(())
    } else {
        Err(Broken::Unequal(clause))
    }
}
