// SPDX-License-Identifier: Apache-2.0
//! A connection taken from the pool, and its transactions: each call's statements sent together, as the driver's typed statements on the unnamed statement, so that none is prepared, and their answers read together; and the three guards that keep a connection that is not clean from the next caller.

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::task::Poll;

use deadpool_postgres::Object;
use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Error, Row};

use crate::fault::{Fault, fault, lost, words};

/// What a write transaction begins with: Postgres's default isolation, stated, so that no setting of the database's changes it.
const WRITE: &str = "BEGIN ISOLATION LEVEL READ COMMITTED, READ WRITE";

/// What a read transaction begins with: the isolation under which every statement sees the rows as they stood when the first began, stated too, and no write.
const READ: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY";

/// A connection taken from a [`Pool`](crate::Pool), which goes back to it as it is dropped, unless it is not clean.
///
/// It is not clean where a call on it failed because the connection is lost, or is in a state that this crate cannot know, or where a transaction was begun on it and not ended: a caller that went away in the middle of one, such as a request whose client left. Then it never goes back: it is taken out of the pool and closed, and the database rolls back what it held open. This crate never sends a statement a second time, on this connection or another.
///
/// A transaction takes its connection, and gives it back only where it ends well, committed or rolled back, so no value of a connection stands on which a transaction is open: nothing can begin a second transaction on a connection whose first is open, and the types hold it.
///
/// Clean is no more than that: a connection that goes back to the pool has no open transaction, and the pool resets nothing else of its session, so what a statement set for the session stays for the next caller; this crate's own statements set nothing for the session, the movers' lock being the transaction's, and a caller's must set nothing either.
pub struct Connection {
    /// What the pool lent, until the connection is dropped.
    object: Option<Object>,
    /// Whether it may go back to the pool.
    state: State,
}

/// Whether a connection may go back to the pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// No transaction is open on it, and nothing has failed it.
    Clean,
    /// A transaction was begun on it and not ended, or a call on it was left before its answers came.
    Open,
    /// A call on it failed because it is lost, or in a state that this crate cannot know.
    Lost,
}

impl Connection {
    /// Returns the connection that `object` holds, clean.
    pub(crate) const fn held(object: Object) -> Self {
        Self {
            object: Some(object),
            state: State::Clean,
        }
    }

    /// Begins a transaction that reads and writes, under Postgres's default isolation, `READ COMMITTED`: each statement sees what was committed before it began, and two transactions at once take no lock of each other's but the rows' and the tables' that their statements take. What two callers at once may and may not do is held by the locks that the caller takes, never by this crate.
    ///
    /// Nothing is sent until its first call: `BEGIN` goes with that call's statements.
    #[must_use]
    pub const fn write(self) -> Transaction {
        Transaction {
            connection: self,
            begin: Some(WRITE),
        }
    }

    /// Begins a transaction that reads and writes nothing, under the isolation `REPEATABLE READ`: every statement of it sees the rows of the database as they stood when its first statement began, whatever others commit meanwhile. It never has a serialization conflict with another transaction (`40001`), since it writes nothing.
    ///
    /// That one state is of rows. The tables and the columns that a statement names are found as they are when it names them. So one that another has dropped or renamed is refused as not there, where no other stands under its name. A table is read as empty, with no fault, where another empties it by `TRUNCATE`, rewrites it by a form of `ALTER TABLE` that does so, or makes it, be it under the name of one that was there, and commits after the read's state was taken. And a column that another adds under the name of one that was there, in a change that commits so, is read in every row as null, or as its constant default, with no fault, whatever the change filled it with and though it is `NOT NULL`. The first statement can meet each of these too, and so can a read of one statement alone: its state is taken before it waits for a table's lock, and the change that it waited for commits after.
    ///
    /// None of this comes to a table that the read has read, which it holds until it ends: a change that takes the whole table, such as `TRUNCATE`, `DROP TABLE` and most forms of `ALTER TABLE`, waits for it. So a read that waits on such a change of one table while it holds another can be ended as a deadlock, [`Fault::Locked`]; and a read is kept short, since each later read of a table waits behind the change that waits for this one.
    ///
    /// Nothing is sent until its first call, as for [`Connection::write`].
    #[must_use]
    pub const fn read(self) -> Transaction {
        Transaction {
            connection: self,
            begin: Some(READ),
        }
    }
}

impl Drop for Connection {
    /// Gives the connection back to the pool where it is clean; otherwise takes it out of the pool, which closes it.
    fn drop(&mut self) {
        if let Some(object) = self.object.take() {
            match self.state {
                State::Clean => drop(object),
                State::Open | State::Lost => drop(Object::take(object)),
            }
        }
    }
}

/// One statement: its text, which names each table with its schema ([`Schema::table`](crate::Schema::table)), and its parameters, each with its type, so that the driver sends it with no statement prepared.
///
/// A column or a parameter whose type is not one of Postgres's own, an enumeration or a domain that a store makes, has the driver prepare a statement of its own and ask the database for that type, at round trips more, once on each connection, which keeps the type; a store keeps to Postgres's own types to send nothing prepared.
#[derive(Clone, Copy, Debug)]
pub struct Statement<'a> {
    /// The text.
    pub text: &'a str,
    /// The parameters, `$1` first, each with its type.
    pub parameters: &'a [(&'a (dyn ToSql + Sync), Type)],
}

/// A transaction on a connection, which it holds until it ends. Each call sends its statements together, `BEGIN` before them on the first and `COMMIT` after them on [`Transaction::commit`], and reads their answers together: one round trip for each call.
///
/// A call that fails ends the transaction, and the connection with it: a statement that the database refuses aborts the transaction, which ends before the call answers, so the connection goes back to the pool clean (a [`Transaction::send`] sends `ROLLBACK` after the refusal, and a [`Transaction::commit`]'s own `COMMIT`, sent with its statements, ends the aborted transaction, which the database rolls back); one that the driver fails on this side, before it is sent, is sent with nothing after it, and its connection, as one that is lost, is taken out of the pool, so the database rolls back what the call began. A transaction that is dropped before it ends, its connection with it, is never handed to another caller open.
pub struct Transaction {
    /// The connection.
    connection: Connection,
    /// What begins the transaction, until it is sent.
    begin: Option<&'static str>,
}

/// One part of a call: a statement with its parameters, whose rows are answered, or a text of statements sent as Postgres's simple query, whose rows are not.
pub(crate) enum Part<'a> {
    /// A statement and its parameters.
    Asked(Statement<'a>),
    /// A text of statements with no parameter.
    Said(&'a str),
}

/// How a call leaves its transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ending {
    /// Open, for another call.
    Open,
    /// Committed.
    Commit,
    /// Rolled back.
    Rollback,
}

/// Why a call failed: the error of its first part that failed, and that part's place among the parts that the call was given; none where it was `BEGIN` or the ending. No error where the connection was already given back, which no call meets.
pub(crate) struct Refusal {
    /// The place of the part that failed.
    pub(crate) part: Option<usize>,
    /// The driver's error.
    pub(crate) error: Option<Error>,
    /// Whether the driver failed the part on this side, as it was first polled, before it was sent.
    pub(crate) unsent: bool,
}

impl Refusal {
    /// Returns the fault that the refusal is: [`Fault::Failed`] with no code where the driver failed the part before it was sent, and otherwise as `judge` sorts its error.
    pub(crate) fn judged(&self, judge: impl Fn(&Error) -> Fault) -> Fault {
        match &self.error {
            None => Fault::Unreachable {
                said: "the connection was given back to its pool".to_owned(),
            },
            Some(error) if self.unsent && !error.is_closed() => Fault::Failed {
                sqlstate: None,
                said: words(error),
            },
            Some(error) => judge(error),
        }
    }

    /// Returns the fault that the refusal is, as [`fault`] sorts its error where it was sent.
    pub(crate) fn fault(&self) -> Fault {
        self.judged(fault)
    }
}

impl Transaction {
    /// Sends `statements` together, `BEGIN` before them where this is the transaction's first call, and returns the transaction with each statement's rows, in their order.
    ///
    /// # Errors
    ///
    /// The fault of the first statement that failed, as [`fault`] sorts it; the transaction is then rolled back and ended, and its connection goes back to the pool, unless it was lost.
    pub async fn send(
        mut self,
        statements: &[Statement<'_>],
    ) -> Result<(Self, Vec<Vec<Row>>), Fault> {
        let parts: Vec<Part<'_>> = statements.iter().copied().map(Part::Asked).collect();
        match self.call(&parts, Ending::Open).await {
            Ok(rows) => Ok((self, rows)),
            Err(refusal) => Err(refusal.fault()),
        }
    }

    /// Sends `statements` and `COMMIT` together, `BEGIN` before them where this is the transaction's first call, and returns the connection, clean, with each statement's rows, in their order. With no statement given and none sent before, it sends nothing.
    ///
    /// # Errors
    ///
    /// The fault of the first statement that failed, or of the commit, as [`fault`] sorts it. Where the database refused a statement or the commit, nothing of the transaction is committed: a statement that the database refuses aborts it. Where the driver failed a statement on this side, before it was sent, nothing of it is committed either: nothing after it is sent, `COMMIT` among them, and the connection is taken out of the pool, which ends the transaction. Where the driver fails on an answer that it cannot read, the statements and `COMMIT` have gone: an answer that it cannot parse is [`Fault::Unreachable`], and a message that it does not expect is [`Fault::Failed`] with no code; the connection is taken out of the pool and closed, and the fault alone does not tell the caller whether the transaction was committed.
    ///
    /// A commit whose call is given up, or whose connection is lost, after it was sent may be committed by the database all the same: the connection is taken out of the pool, and what the call wrote is to be read again before it is called unwritten.
    pub async fn commit(
        mut self,
        statements: &[Statement<'_>],
    ) -> Result<(Connection, Vec<Vec<Row>>), Fault> {
        let parts: Vec<Part<'_>> = statements.iter().copied().map(Part::Asked).collect();
        match self.call(&parts, Ending::Commit).await {
            Ok(rows) => Ok((self.connection, rows)),
            Err(refusal) => Err(refusal.fault()),
        }
    }

    /// Rolls the transaction back, where anything of it was sent, and returns the connection, clean.
    ///
    /// # Errors
    ///
    /// As [`fault`] sorts what the rollback met; the connection is then taken out of the pool.
    pub async fn rollback(mut self) -> Result<Connection, Fault> {
        match self.call(&[], Ending::Rollback).await {
            Ok(_) => Ok(self.connection),
            Err(refusal) => Err(refusal.fault()),
        }
    }

    /// Returns the connection of a transaction that a call ended well.
    pub(crate) fn ended(self) -> Connection {
        self.connection
    }

    /// Sends `parts` together, after `BEGIN` where it is still to be sent and before what `ending` sends, and returns the rows of each part that asks, in their order. The connection is open from the moment the first is sent until the transaction ends, so a call that is left before its answers come leaves it open, and it is taken out of the pool.
    ///
    /// Where a part fails on this side as it is first polled, before it is sent, nothing after it is sent, the ending among them; the connection is then lost, as for every failure that is not the database's answer, so it goes back to no pool, and the database rolls back what the parts before it began as the connection closes. No round trip is spent on a `ROLLBACK` for a call that this side could not send, and one rule judges every failure that is not the database's.
    pub(crate) async fn call(
        &mut self,
        parts: &[Part<'_>],
        ending: Ending,
    ) -> Result<Vec<Vec<Row>>, Refusal> {
        let connection = &mut self.connection;
        let Some(object) = connection.object.as_ref() else {
            return Err(Refusal {
                part: None,
                error: None,
                unsent: false,
            });
        };
        let client: &Client = object;
        let begin = self.begin.take();
        let end = match ending {
            Ending::Open => None,
            Ending::Commit => Some("COMMIT"),
            Ending::Rollback => Some("ROLLBACK"),
        };
        if begin.is_none() && end.is_none() && parts.is_empty() {
            return Ok(Vec::new());
        }
        if begin.is_some() && parts.is_empty() && ending != Ending::Open {
            return Ok(Vec::new());
        }
        let mut places = Vec::new();
        let mut flight: Vec<Flying<'_>> = Vec::new();
        if let Some(text) = begin {
            places.push(None);
            flight.push(said(client, text));
        }
        for (place, part) in parts.iter().enumerate() {
            places.push(Some(place));
            flight.push(match part {
                Part::Asked(statement) => asked(client, *statement),
                Part::Said(text) => said(client, text),
            });
        }
        if let Some(text) = end {
            places.push(None);
            flight.push(said(client, text));
        }
        connection.state = State::Open;
        let (answers, unsent) = together(flight).await;
        let mut rows = Vec::new();
        let mut first = None;
        for (index, (place, answer)) in places.into_iter().zip(answers).enumerate() {
            match answer {
                Ok(Some(answered)) => rows.push(answered),
                Ok(None) => {}
                Err(error) => {
                    first.get_or_insert((place, error, unsent == Some(index)));
                }
            }
        }
        let Some((part, error, failed_unsent)) = first else {
            if ending != Ending::Open {
                connection.state = State::Clean;
            }
            return Ok(rows);
        };
        connection.state = if lost(&error) {
            State::Lost
        } else if ending != Ending::Open && unsent.is_none() {
            State::Clean
        } else {
            match client.batch_execute("ROLLBACK").await {
                Ok(()) => State::Clean,
                Err(_) => State::Lost,
            }
        };
        Err(Refusal {
            part,
            error: Some(error),
            unsent: failed_unsent,
        })
    }
}

/// A part of a call, sent as it is first polled: the rows that it answers, none for a text of statements, or the driver's error.
type Flying<'f> = Pin<Box<dyn Future<Output = Result<Option<Vec<Row>>, Error>> + Send + 'f>>;

/// Returns `statement` as a part of a call: the driver's typed call on the unnamed statement, which prepares nothing.
fn asked<'f>(client: &'f Client, statement: Statement<'f>) -> Flying<'f> {
    Box::pin(async move {
        client
            .query_typed(statement.text, statement.parameters)
            .await
            .map(Some)
    })
}

/// Returns `text` as a part of a call: Postgres's simple query, which answers no rows here.
fn said<'f>(client: &'f Client, text: &'f str) -> Flying<'f> {
    Box::pin(async move { client.batch_execute(text).await.map(|()| None) })
}

/// Returns what each of `flight` that was sent answers, in their order, once all have answered, and the place of the one that failed on this side and was not sent, where one did. Each is polled first in its order, and the driver sends a request as it is first polled, so all are sent before any answer is read: one round trip for them all. Where one fails as it is first polled, before it is sent, none after it is polled, so none after it is sent.
async fn together(
    mut flight: Vec<Flying<'_>>,
) -> (Vec<Result<Option<Vec<Row>>, Error>>, Option<usize>) {
    let mut answers: Vec<Option<Result<Option<Vec<Row>>, Error>>> =
        flight.iter().map(|_| None).collect();
    let mut first = true;
    let mut unsent = None;
    poll_fn(|context| {
        let mut waiting = false;
        let sent = unsent.map_or(flight.len(), |place| place + 1);
        for (place, (part, answer)) in flight
            .iter_mut()
            .zip(answers.iter_mut())
            .take(sent)
            .enumerate()
        {
            if answer.is_none() {
                match part.as_mut().poll(context) {
                    Poll::Ready(answered) => {
                        let failed = first && answered.is_err();
                        *answer = Some(answered);
                        if failed {
                            unsent = Some(place);
                            break;
                        }
                    }
                    Poll::Pending => waiting = true,
                }
            }
        }
        first = false;
        if waiting {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    })
    .await;
    (answers.into_iter().flatten().collect(), unsent)
}
