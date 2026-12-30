// SPDX-License-Identifier: Apache-2.0
//! The two shapes of a call of the ports, each on a connection that the [`Gate`] gave: a read, whose statements go together with its end; and a write that judges, [`Writing`], whose first call locks and reads what it is judged by and whose second writes and commits, or rolls back where it is refused.

use kept_runs::NotRead;
use postgres::{NotCommitted, Row, Transaction};

use crate::asked::{Asked, parameters, statements};
use crate::gate::{Doubt, Gate};
use crate::unserved::unserved;

/// Opens one read on a connection that `gate` gives, sends `asked` in it with its end, and returns the rows that each answers, in their order: one state of the rows throughout, as `Connection::read` holds it, in one round trip.
pub(crate) async fn read<const COUNT: usize>(
    gate: &Gate,
    asked: [Asked<'_>; COUNT],
) -> Result<[Vec<Row>; COUNT], NotRead> {
    let parameters = parameters(&asked);
    let statements = statements(&asked, &parameters);
    let connection = gate.take().await?;
    let (_, answers) = (connection.read().commit(&statements).await)
        .map_err(|not_committed| unserved(&not_committed.into_fault()))?;
    answers.try_into().map_err(|_| NotRead::Unavailable)
}

/// A write that is open: its transaction, and what its commit owes the gate.
pub(crate) struct Writing<'g> {
    /// The transaction.
    transaction: Transaction,
    /// The gate, where the write is a live one, whose commit leaves a doubt there unless it is settled; none for a write of another port, from which no runner goes on.
    live: Option<&'g Gate>,
}

impl<'g> Writing<'g> {
    /// Opens a write on a connection that `gate` gives, of which nothing is sent until its first call.
    pub(crate) async fn opened(gate: &Gate) -> Result<Self, NotRead> {
        Ok(Self {
            transaction: gate.take().await?.write(),
            live: None,
        })
    }

    /// Begins a write on a connection that `gate` gives, sends `asked` in it, the first of which takes the lock on which every other write of the same rows waits, and returns it, open, with the rows that each answers, in their order: one round trip. Each statement sees what was committed before it began, so what stands after the lock was read as the last to hold the lock left it.
    pub(crate) async fn begun<const COUNT: usize>(
        gate: &Gate,
        asked: [Asked<'_>; COUNT],
    ) -> Result<(Self, [Vec<Row>; COUNT]), NotRead> {
        let Self { transaction, live } = Self::opened(gate).await?;
        let (transaction, answers) = sent(transaction, &asked).await?;
        let answers = answers.try_into().map_err(|_| NotRead::Unavailable)?;
        Ok((Self { transaction, live }, answers))
    }

    /// Begins a live write as [`Writing::begun`] does, with the lock of the live writes (`crate::gate`) in the same call, and has its commit leave a doubt in `gate` unless it is settled. The lock is taken in the call before the one that commits, so that it is held before a commit is sent. Its place among the statements of its call carries nothing: a write that is given up, or dropped, in that call has sent no commit, and keeps nothing.
    pub(crate) async fn live<const COUNT: usize>(
        gate: &'g Gate,
        asked: [Asked<'_>; COUNT],
    ) -> Result<(Self, [Vec<Row>; COUNT]), NotRead> {
        let transaction = gate.take().await?.write();
        let asked: Vec<_> = [gate.sharing()].into_iter().chain(asked).collect();
        let (transaction, answers) = sent(transaction, &asked).await?;
        let answers: Vec<_> = answers.into_iter().skip(1).collect();
        let answers = answers.try_into().map_err(|_| NotRead::Unavailable)?;
        let live = Some(gate);
        Ok((Self { transaction, live }, answers))
    }

    /// Ends the write as it was `judged`: sends what makes it, with the commit, and returns its answer; or rolls back and returns why it is refused.
    pub(crate) async fn concluded<Answer, Refused: From<NotRead>>(
        self,
        judged: Result<(Answer, Vec<Asked<'_>>), Refused>,
    ) -> Result<Answer, Refused> {
        match judged {
            Ok((answer, asked)) => {
                self.committed(&asked).await?;
                Ok(answer)
            }
            Err(refused) => {
                self.rolled_back().await;
                Err(refused)
            }
        }
    }

    /// Rolls the write back. What the rollback meets changes nothing of the call's answer: a transaction that is not committed keeps nothing.
    pub(crate) async fn rolled_back(self) {
        drop(self.transaction.rollback().await);
    }

    /// Sends `asked` with the commit; that of a live write leaves its doubt unless the answer says that the write is kept, or never will be. One that is not answered as made is unavailable or unreadable by its fault alone, settled or not: the ports say no more of it than that it is kept whole or not at all.
    async fn committed(self, asked: &[Asked<'_>]) -> Result<(), NotRead> {
        let parameters = parameters(asked);
        let statements = statements(asked, &parameters);
        let doubt = Doubt::of(self.live);
        match self.transaction.commit(&statements).await {
            Ok(_) => {
                doubt.settled();
                Ok(())
            }
            Err(NotCommitted::Never(fault)) => {
                doubt.settled();
                Err(unserved(&fault))
            }
            Err(NotCommitted::Unsettled(fault)) => {
                drop(doubt);
                Err(unserved(&fault))
            }
        }
    }
}

/// Sends `asked` in `transaction`, and returns it, open, with the rows that each answers, in their order.
async fn sent(
    transaction: Transaction,
    asked: &[Asked<'_>],
) -> Result<(Transaction, Vec<Vec<Row>>), NotRead> {
    let parameters = parameters(asked);
    (transaction.send(&statements(asked, &parameters)).await).map_err(|fault| unserved(&fault))
}
