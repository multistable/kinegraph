// SPDX-License-Identifier: Apache-2.0
//! The gate, by which every call of the ports takes its connection: while it is not known whether a live write was kept, it lets none through.
//!
//! A live write is one of the local runner's own port, from which the runner goes on: what it reads after a write that was answered as unavailable must be what stays. So each live write takes a lock of the store's ([`Gate::sharing`]) in the call before the one that commits, and holds it until it is over; a commit that no answer settles, or that its caller drops, leaves a [`Doubt`]; and while a doubt stands, each call first asks whether any transaction holds that lock ([`in_flight`]). Where none does, each write that left a doubt by then is over: it is kept, and every later statement sees it, or it never will be.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use kept_runs::NotRead;
use postgres::{Connection, Pool, Schema};

use crate::asked::{Asked, Value, parameters, statements};
use crate::unserved::unserved;

/// The first key of the lock that a live write holds, beside the hash of the schema's name: the bytes of `kglw`. A lock of another's on the two keys is unlikely, and is met so:
///
/// - While any other holds it, each call that finds a doubt standing is unavailable. Another program may, and so may the live writes of a second store of the database, whose schema's name hashes alike.
/// - While another program holds it alone, which no store does, each live write waits at it too, and is unavailable where that lasts for the limit of a call; it has sent no commit then, and leaves no doubt.
///
/// `hashtext` is the server's own function, which Postgres does not document. All that is asked of it is that it gives one name one key in one database, where a live write and an ask both work it out. A database without it refuses each ask, so no call of the ports is served, and each is unavailable.
const LOCK_CLASS: i32 = 0x6b67_6c77;

/// The pool of the adapter's connections, with the doubts of the live writes of which it is not known whether they were kept.
pub(crate) struct Gate {
    /// The pool.
    pool: Arc<Pool>,
    /// The doubts.
    doubts: Doubts,
}

impl Gate {
    /// Returns the gate over `pool`, with one doubt: a live write of the server that had the store before may be in flight.
    pub(crate) const fn new(pool: Arc<Pool>) -> Self {
        Self {
            pool,
            doubts: Doubts::one(),
        }
    }

    /// Returns the pool, whose connections pass no gate: for what is no call of the ports.
    pub(crate) fn pool(&self) -> &Pool {
        &self.pool
    }

    /// Takes a connection of the pool for one call. Where a doubt stands, it first asks on it whether a live write is in flight, in a transaction of its own, one round trip, so that the call's own transaction reads what stands after; and where none is, the doubts that stood as it asked stand no longer, and one that was left since does.
    ///
    /// # Errors
    ///
    /// [`NotRead::Unavailable`] where a live write is in flight, and where the ask is not answered with its one boolean, whatever kept it from that: the ask reads nothing of the store's, so nothing that it meets says that what the store holds cannot be read. As [`unserved`] answers what keeps a connection from being had.
    pub(crate) async fn take(&self) -> Result<Connection, NotRead> {
        let connection = (self.pool.take().await).map_err(|fault| unserved(&fault))?;
        let Some(left) = self.doubts.standing() else {
            return Ok(connection);
        };
        let asked = [in_flight(self.pool.schema())];
        let parameters = parameters(&asked);
        let (connection, answers) = (connection
            .read()
            .commit(&statements(&asked, &parameters))
            .await)
            .map_err(|_| NotRead::Unavailable)?;
        let row = (answers.first().and_then(|rows| rows.first())).ok_or(NotRead::Unavailable)?;
        let held: bool = row.try_get(0).map_err(|_| NotRead::Unavailable)?;
        if held {
            return Err(NotRead::Unavailable);
        }
        self.doubts.over(left);
        Ok(connection)
    }

    /// Returns what takes the lock of the live writes of the store, shared, until the transaction ends. Any number hold it at once, and none waits for another there, since no call takes it alone: it is there to be seen by [`in_flight`]. A write sends its commit only once this was answered, so one whose commit may have reached the database holds it; and Postgres lets a transaction's locks go once every later statement sees what it wrote, or none ever will.
    pub(crate) fn sharing(&self) -> Asked<'_> {
        Asked {
            text: format!(
                "SELECT pg_catalog.pg_advisory_xact_lock_shared({LOCK_CLASS}, \
                 pg_catalog.hashtext($1))"
            ),
            values: vec![Value::text(self.pool.schema().name())],
        }
    }
}

/// How many doubts were left, and how many of them are of writes that are known to be over, always the first ones: so a doubt that is left while an ask is out stands after its answer.
struct Doubts {
    /// How many were left.
    left: AtomicU64,
    /// How many of the first of them stand no longer.
    over: AtomicU64,
}

impl Doubts {
    /// Returns one doubt, which stands.
    const fn one() -> Self {
        Self {
            left: AtomicU64::new(1),
            over: AtomicU64::new(0),
        }
    }

    /// Leaves one more.
    fn leave(&self) {
        self.left.fetch_add(1, Ordering::SeqCst);
    }

    /// Returns how many were left, where one of them stands, and none where none does.
    fn standing(&self) -> Option<u64> {
        let left = self.left.load(Ordering::SeqCst);
        (self.over.load(Ordering::SeqCst) < left).then_some(left)
    }

    /// Takes the first `left` doubts away, whose writes are over.
    fn over(&self, left: u64) {
        self.over.fetch_max(left, Ordering::SeqCst);
    }
}

/// What a commit of a live write leaves in the gate as it is dropped where nothing settled whether the write was kept: no answer said so, or the caller dropped the call. It is made before the commit is sent.
pub(crate) struct Doubt<'g> {
    /// The gate; none once the commit is settled, and for a write that is no live one.
    gate: Option<&'g Gate>,
}

impl<'g> Doubt<'g> {
    /// Returns the doubt that a commit leaves in `live`, the gate of a live write; that of any other write, with none, leaves nothing.
    pub(crate) const fn of(live: Option<&'g Gate>) -> Self {
        Self { gate: live }
    }

    /// Leaves no doubt: the commit's answer said that the write is kept, or that it never will be.
    pub(crate) fn settled(mut self) {
        self.gate = None;
    }
}

impl Drop for Doubt<'_> {
    /// Leaves the doubt in the gate, unless the commit was settled.
    fn drop(&mut self) {
        if let Some(gate) = self.gate {
            gate.doubts.leave();
        }
    }
}

/// Returns what asks whether any transaction holds the lock of the live writes of the store in `schema`, as `pg_locks` shows it: a lock of two keys (`objsubid` 2) in this database, by both keys. It waits for nobody, and holds nobody up.
fn in_flight(schema: &Schema) -> Asked<'_> {
    Asked {
        text: format!(
            "SELECT EXISTS (SELECT FROM pg_catalog.pg_locks WHERE locktype = 'advisory' \
             AND database = (SELECT oid FROM pg_catalog.pg_database \
             WHERE datname = pg_catalog.current_database()) \
             AND classid = {LOCK_CLASS}::pg_catalog.oid \
             AND objid = pg_catalog.hashtext($1)::pg_catalog.oid AND objsubid = 2)"
        ),
        values: vec![Value::text(schema.name())],
    }
}

#[cfg(test)]
mod tests {
    use super::Doubts;

    /// An ask takes away the doubts that stood as it was sent, and none that was left since; and an answer that comes after a later one's brings none back.
    ///
    /// Scenario: of one doubt, how many were left is read, as an ask does before it is sent; another is left; the first ask's answer takes away what it read; a second ask reads and is answered; and the first ask's answer is given again.
    ///
    /// Expected behavior:
    /// - the first ask reads 1, and after its answer a doubt stands, the second;
    /// - after the second's answer none stands, and none does after the first's is given again.
    #[test]
    fn an_ask_takes_away_the_doubts_that_stood_as_it_was_sent() {
        let doubts = Doubts::one();

        let first = doubts.standing();
        doubts.leave();
        doubts.over(first.unwrap());
        let second = doubts.standing();
        doubts.over(second.unwrap());
        let after = doubts.standing();
        doubts.over(first.unwrap());

        assert_eq!(
            (first, second, after, doubts.standing()),
            (Some(1), Some(2), None, None)
        );
    }
}
