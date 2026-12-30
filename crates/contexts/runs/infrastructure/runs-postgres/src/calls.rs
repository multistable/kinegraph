// SPDX-License-Identifier: Apache-2.0
//! The two shapes of a call over the pool: a read, whose statements go together with its end, and a write that judges, whose first call locks and reads what it is judged by and whose second writes and commits, or rolls back where it is refused.

use kept_runs::NotRead;
use postgres::{Pool, Row, Transaction};

use crate::asked::{Asked, parameters, statements};
use crate::unserved::unserved;

/// Opens one read on a connection of `pool`, sends `asked` in it with its end, and returns the rows that each answers, in their order: one state of the rows throughout, as `Connection::read` holds it, in one round trip.
pub(crate) async fn read<const COUNT: usize>(
    pool: &Pool,
    asked: [Asked<'_>; COUNT],
) -> Result<[Vec<Row>; COUNT], NotRead> {
    let parameters = parameters(&asked);
    let statements = statements(&asked, &parameters);
    let connection = (pool.take().await).map_err(|fault| unserved(&fault))?;
    let (_, answers) = (connection.read().commit(&statements).await)
        .map_err(|not_committed| unserved(&not_committed.into_fault()))?;
    answers.try_into().map_err(|_| NotRead::Unavailable)
}

/// Begins a write on a connection of `pool`, sends `asked` in it, the first of which takes the lock on which every other write of the same rows waits, and returns it, open, with the rows that each answers, in their order: one round trip. Each statement sees what was committed before it began, so what stands after the lock was read as the last to hold the lock left it.
pub(crate) async fn begun<const COUNT: usize>(
    pool: &Pool,
    asked: [Asked<'_>; COUNT],
) -> Result<(Transaction, [Vec<Row>; COUNT]), NotRead> {
    let parameters = parameters(&asked);
    let statements = statements(&asked, &parameters);
    let writing = (pool.take().await)
        .map_err(|fault| unserved(&fault))?
        .write();
    let (writing, answers) = (writing.send(&statements).await).map_err(|fault| unserved(&fault))?;
    let answers = answers.try_into().map_err(|_| NotRead::Unavailable)?;
    Ok((writing, answers))
}

/// Ends `writing` as it was `judged`: sends what makes the write, with the commit, and returns its answer; or rolls back and returns why the write is refused. What the rollback meets changes nothing of that: a transaction that is not committed keeps nothing.
pub(crate) async fn concluded<Answer, Refused: From<NotRead>>(
    writing: Transaction,
    judged: Result<(Answer, Vec<Asked<'_>>), Refused>,
) -> Result<Answer, Refused> {
    match judged {
        Ok((answer, asked)) => {
            let parameters = parameters(&asked);
            (writing.commit(&statements(&asked, &parameters)).await)
                .map_err(|not_committed| unserved(&not_committed.into_fault()))?;
            Ok(answer)
        }
        Err(refused) => {
            drop(writing.rollback().await);
            Err(refused)
        }
    }
}
