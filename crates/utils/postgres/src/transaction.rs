// SPDX-License-Identifier: Apache-2.0
//! A connection taken from the pool, and its transactions: each call's statements sent together, as the driver's typed statements on the unnamed statement, so that none is prepared, and their answers read together, within the limit of a call; and the three guards that keep a connection that is not clean from the next caller.

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::task::Poll;
use std::time::Duration;

use deadpool_postgres::Object;
use tokio::time::{Instant, timeout_at};
use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Error, Row};

use crate::fault::{Fault, NotCommitted, fault, lost, words};

/// What a write transaction begins with: Postgres's default isolation, stated, so that no setting of the database's changes it; and that it writes, without which a session of the pool's reads only.
const WRITE: &str = "BEGIN ISOLATION LEVEL READ COMMITTED, READ WRITE";

/// What a read transaction begins with: the isolation under which every statement sees the rows as they stood when the first began, stated too, and no write.
const READ: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY";

/// The tenths of the pool's limit that the database is given for one statement, and for its wait for a transaction's next call: nine, so that what the database answers at its own limit has the last tenth to come in, on the connection that asked, where the statement began within the call's first tenth.
const DATABASE_TENTHS: u32 = 9;

/// Returns `begin` with the database's own limits after it, set for the transaction alone, in [`DATABASE_TENTHS`] of `limit`: how long one statement may take, its wait for a lock among it, after which the statement is refused (`57014`); and how long the database waits for the transaction's next call, after which it ends the session, and the transaction with it. Each is in whole milliseconds.
fn limited(begin: &str, limit: Duration) -> String {
    let given = (limit.saturating_mul(DATABASE_TENTHS) / 10).as_millis();
    let given = i32::try_from(given).unwrap_or(i32::MAX);
    format!(
        "{begin}; SET LOCAL statement_timeout = {given}; \
         SET LOCAL idle_in_transaction_session_timeout = {given}"
    )
}

/// Returns what `future` gives by `until`, or none where it gives nothing by then; with no `until`, it is awaited to its end.
async fn within<F: Future>(until: Option<Instant>, future: F) -> Option<F::Output> {
    match until {
        Some(until) => timeout_at(until, future).await.ok(),
        None => Some(future.await),
    }
}

/// A connection taken from a [`Pool`](crate::Pool), which goes back to it as it is dropped, unless it is not clean.
///
/// It is not clean where a call on it failed because the connection is lost, or is in a state that this crate cannot know, or where a transaction was begun on it and not ended: a caller that went away in the middle of one, such as a request whose client left. Then it never goes back: it is taken out of the pool and closed, and the database rolls back what it held open. This crate never sends a [`Statement`] a second time, on this connection or another.
///
/// A transaction takes its connection, and gives it back only where it ends well, committed or rolled back, so no value of a connection stands on which a transaction is open: nothing can begin a second transaction on a connection whose first is open, and the types hold it.
///
/// Clean is no more than that: a connection that goes back to the pool has no open transaction, and the pool resets nothing else of its session, so what a statement set for the session stays for the next caller; this crate's own statements set nothing for the session, the movers' lock and the limits being the transaction's, and a caller's must set nothing either.
pub struct Connection {
    /// What the pool lent, until the connection is dropped.
    object: Option<Object>,
    /// Whether it may go back to the pool.
    state: State,
    /// The pool's limit: how long one call may take.
    limit: Duration,
    /// What the take left of the limit, for the first call; none once a call was made.
    left: Option<Duration>,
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
    /// Returns the connection that `object` holds, clean, each call of which may take `limit`, less, for the first, the time that the take of it `took`.
    pub(crate) const fn held(object: Object, limit: Duration, took: Duration) -> Self {
        Self {
            object: Some(object),
            state: State::Clean,
            limit,
            left: Some(limit.saturating_sub(took)),
        }
    }

    /// Begins a transaction that reads and writes, under Postgres's default isolation, `READ COMMITTED`: each statement sees what was committed before it began, and two transactions at once take no lock of each other's but the rows' and the tables' that their statements take. What two callers at once may and may not do is held by the locks that the caller takes, never by this crate.
    ///
    /// Nothing is sent until its first call: `BEGIN` goes with that call's statements, and the database's own limits with it, as the head of the crate says.
    #[must_use]
    pub fn write(self) -> Transaction {
        self.begun(WRITE)
    }

    /// Begins a transaction that reads and writes nothing, under the isolation `REPEATABLE READ`: every statement of it sees the rows of the database as they stood when its first statement began, whatever others commit meanwhile. It never has a serialization conflict with another transaction (`40001`), since it writes nothing.
    ///
    /// That one state is of rows. The tables and the columns that a statement names are found as they are when it names them. So one that another has dropped or renamed is refused as not there, where no other stands under its name. A table is read as empty, with no fault, where another empties it by `TRUNCATE`, rewrites it by a form of `ALTER TABLE` that does so, or makes it, be it under the name of one that was there, and commits after the read's state was taken. And a column that another adds under the name of one that was there, in a change that commits so, is read in every row as null, or as its constant default, with no fault, whatever the change filled it with and though it is `NOT NULL`. The first statement can meet each of these too, and so can a read of one statement alone: its state is taken before it waits for a table's lock, and the change that it waited for commits after.
    ///
    /// None of this comes to a table that the read has read, which it holds until it ends: a change that takes the whole table, such as `TRUNCATE`, `DROP TABLE` and most forms of `ALTER TABLE`, waits for it. So a read that waits on such a change of one table while it holds another can be ended as a deadlock, [`Fault::Locked`]; and a read is kept short, since each later read of a table waits behind the change that waits for this one.
    ///
    /// Nothing is sent until its first call, as for [`Connection::write`].
    #[must_use]
    pub fn read(self) -> Transaction {
        self.begun(READ)
    }

    /// Begins a move's transaction: a write's, whose calls have no limit, of the pool's or of the database's.
    pub(crate) fn moving(self) -> Transaction {
        Transaction {
            begin: Some(WRITE.to_owned()),
            limit: None,
            connection: self,
        }
    }

    /// Begins a transaction by `begin`, with the pool's limit for each of its calls, and the database's own beside it.
    fn begun(self, begin: &str) -> Transaction {
        Transaction {
            begin: Some(limited(begin, self.limit)),
            limit: Some(self.limit),
            connection: self,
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
/// A statement of a call begins and ends no transaction and sets no savepoint; it sets, prepares and locks nothing for the session, and listens for nothing and notifies no one, since it would do so though the call's `BEGIN` is refused, as the head of the crate says, and since what the session holds stays for the next caller of its connection; and its rows hold only types that the driver knows without asking the database, Postgres's own among them: a call is of one transaction, which the first refusal aborts, and [`NotCommitted::Never`] is said of such calls.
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
/// A call that fails ends the transaction, and the connection with it: a statement that the database refuses aborts the transaction, which ends before the call answers, so the connection goes back to the pool clean (a [`Transaction::send`] sends `ROLLBACK` after the refusal, and so does a read of what stands, a move's under its lock or [`found`](crate::found)'s; the `COMMIT` that a [`Transaction::commit`] and a move's own statements are sent with ends the aborted transaction, which the database rolls back, and a `ROLLBACK` goes after a `COMMIT` that the database refuses, since one refused before it ran, as where a cancel meets it, leaves the transaction open); one that the driver fails on this side, before it is sent, is sent with nothing after it, and its connection, as one that is lost, is taken out of the pool, so the database rolls back what the call began. A call that is not answered within the pool's limit is given up as [`Fault::Waited`], and its connection is taken out of the pool and closed; the database may go on with it, as the head of the crate says. A transaction that is dropped before it ends, its connection with it, is never handed to another caller open.
pub struct Transaction {
    /// The connection.
    connection: Connection,
    /// What begins the transaction, until it is sent.
    begin: Option<String>,
    /// How long one call of it may take; none for a move's.
    limit: Option<Duration>,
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

impl Ending {
    /// Returns what is sent last in the call, after its parts, where the transaction is ended.
    const fn sent(self) -> Option<&'static str> {
        match self {
            Self::Open => None,
            Self::Commit => Some("COMMIT"),
            Self::Rollback => Some("ROLLBACK"),
        }
    }
}

/// Why a call failed, and of its first part that failed, the place among the parts that the call was given; none where it was `BEGIN` or the ending, or where the call failed whole.
pub(crate) struct Refusal {
    /// The place of the part that failed.
    pub(crate) part: Option<usize>,
    /// Why it failed.
    pub(crate) why: Why,
    /// Whether `COMMIT` was sent, and no answer says what became of the transaction.
    pub(crate) unsettled: bool,
}

/// What failed a call.
pub(crate) enum Why {
    /// The connection was already given back, which no call meets.
    GivenBack,
    /// The call was not answered within its limit.
    Waited,
    /// The driver failed the part on this side, as it was first polled, before it was sent.
    Unsent(Error),
    /// What the driver met of a part that was sent.
    Failed(Error),
}

impl Refusal {
    /// Returns the fault that the refusal is: [`Fault::Failed`] with no code where the driver failed the part before it was sent, [`Fault::Waited`] where the limit passed, and otherwise as `judge` sorts its error.
    pub(crate) fn judged(&self, judge: impl Fn(&Error) -> Fault) -> Fault {
        match &self.why {
            Why::GivenBack => Fault::Unreachable {
                sqlstate: None,
                said: "the connection was given back to its pool".to_owned(),
            },
            Why::Waited => Fault::Waited,
            Why::Unsent(error) if !error.is_closed() => Fault::Failed {
                sqlstate: None,
                said: words(error),
            },
            Why::Unsent(error) | Why::Failed(error) => judge(error),
        }
    }

    /// Returns the fault that the refusal is, as [`fault`] sorts its error where it was sent.
    pub(crate) fn fault(&self) -> Fault {
        self.judged(fault)
    }

    /// Returns why the commit that the refusal ended is not answered as made.
    fn not_committed(&self) -> NotCommitted {
        if self.unsettled {
            NotCommitted::Unsettled(self.fault())
        } else {
            NotCommitted::Never(self.fault())
        }
    }
}

impl Transaction {
    /// Sends `statements` together, `BEGIN` before them where this is the transaction's first call, and returns the transaction with each statement's rows, in their order.
    ///
    /// # Errors
    ///
    /// The fault of the first statement that failed, as [`fault`] sorts it, or [`Fault::Waited`] where the limit passed; the transaction is then rolled back and ended, and its connection goes back to the pool, unless it was lost or the call was given up.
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
    /// [`NotCommitted::Never`] where nothing of the transaction is committed or ever will be, with the fault of the first statement that failed, or of the commit, as [`fault`] sorts it: a statement that the database refuses aborts the transaction, which its `COMMIT` then ends, or a `ROLLBACK` after a `COMMIT` that is refused itself, so the connection goes back to the pool; and where the driver failed a statement on this side, before it was sent, nothing after it is sent, `COMMIT` among them, and the connection is taken out of the pool, which ends the transaction.
    ///
    /// [`NotCommitted::Unsettled`] where `COMMIT` was sent and no answer says what became of it, with what was met: the limit passed ([`Fault::Waited`]), the connection was lost or the database ended the session ([`Fault::Unreachable`]), or its answer is one that the driver does not expect ([`Fault::Failed`] with no code). The connection is taken out of the pool and closed, and the database may commit the transaction all the same, before this answer or after it, so what the call wrote is to be read again before it is called unwritten, and a read before the database has ended the transaction may miss it.
    pub async fn commit(
        mut self,
        statements: &[Statement<'_>],
    ) -> Result<(Connection, Vec<Vec<Row>>), NotCommitted> {
        let parts: Vec<Part<'_>> = statements.iter().copied().map(Part::Asked).collect();
        match self.call(&parts, Ending::Commit).await {
            Ok(rows) => Ok((self.connection, rows)),
            Err(refusal) => Err(refusal.not_committed()),
        }
    }

    /// Rolls the transaction back, where anything of it was sent, and returns the connection, clean.
    ///
    /// # Errors
    ///
    /// As [`fault`] sorts what the rollback met, or [`Fault::Waited`] where the limit passed; the connection is then taken out of the pool, unless the database refused the `ROLLBACK` and answered one after it.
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
    ///
    /// The transaction is over where the database answered its ending, whatever it refused before it. Where it refused the ending, nothing says whether it had begun to end the transaction, as where a check that waits for the commit fails it, or not, as where a cancel meets it before it runs: a `ROLLBACK` then goes after it, as after a statement that is refused with no ending behind it, and ends the transaction in either case.
    ///
    /// The whole call, a `ROLLBACK` after a refusal among it, is given up once the transaction's limit has passed, the first on a connection once what the take left of it has; the connection is then lost.
    pub(crate) async fn call(
        &mut self,
        parts: &[Part<'_>],
        ending: Ending,
    ) -> Result<Vec<Vec<Row>>, Refusal> {
        let connection = &mut self.connection;
        let Some(object) = connection.object.as_ref() else {
            return Err(Refusal {
                part: None,
                why: Why::GivenBack,
                unsettled: false,
            });
        };
        let client: &Client = object;
        let begin = self.begin.take();
        let end = ending.sent();
        if begin.is_none() && end.is_none() && parts.is_empty() {
            return Ok(Vec::new());
        }
        if begin.is_some() && parts.is_empty() && ending != Ending::Open {
            return Ok(Vec::new());
        }
        let (places, flight): (Vec<_>, Vec<_>) =
            flying(client, begin.as_deref(), parts, end).unzip();
        connection.state = State::Open;
        let left = connection.left.take();
        let until = (self.limit.map(|limit| left.unwrap_or(limit)))
            .and_then(|limit| Instant::now().checked_add(limit));
        let count = flight.len();
        let mut unsent = None;
        let answers = within(until, together(flight, &mut unsent)).await;
        let commit_sent = ending == Ending::Commit && unsent.is_none_or(|place| place + 1 == count);
        let Some(answers) = answers else {
            connection.state = State::Lost;
            return Err(Refusal {
                part: None,
                why: Why::Waited,
                unsettled: commit_sent,
            });
        };
        let ended = ending != Ending::Open && answers.last().is_some_and(Result::is_ok);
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
            if ended {
                connection.state = State::Clean;
            }
            return Ok(rows);
        };
        let unsettled = commit_sent && lost(&error);
        connection.state = if lost(&error) {
            State::Lost
        } else if ended {
            State::Clean
        } else {
            match within(until, client.batch_execute("ROLLBACK")).await {
                Some(Ok(())) => State::Clean,
                Some(Err(_)) | None => State::Lost,
            }
        };
        let why = if failed_unsent {
            Why::Unsent(error)
        } else {
            Why::Failed(error)
        };
        Err(Refusal {
            part,
            why,
            unsettled,
        })
    }
}

/// A part of a call, sent as it is first polled: the rows that it answers, none for a text of statements, or the driver's error.
type Flying<'f> = Pin<Box<dyn Future<Output = Result<Option<Vec<Row>>, Error>> + Send + 'f>>;

/// Returns what a call sends, in its order, each with its place among the parts that the call was given, which `begin` and `end` have none of.
fn flying<'f>(
    client: &'f Client,
    begin: Option<&'f str>,
    parts: &'f [Part<'f>],
    end: Option<&'f str>,
) -> impl Iterator<Item = (Option<usize>, Flying<'f>)> {
    let aside = move |text: Option<&'f str>| text.map(|text| (None, said(client, text)));
    let given = parts.iter().enumerate().map(move |(place, part)| {
        let flying = match part {
            Part::Asked(statement) => asked(client, *statement),
            Part::Said(text) => said(client, text),
        };
        (Some(place), flying)
    });
    aside(begin).into_iter().chain(given).chain(aside(end))
}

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

/// Returns what each of `flight` that was sent answers, in their order, once all have answered, and writes in `unsent`, before any answer is awaited, the place of the one that failed on this side and was not sent, where one did. Each is polled first in its order, and the driver sends a request as it is first polled, so all are sent before any answer is read: one round trip for them all. Where one fails as it is first polled, before it is sent, none after it is polled, so none after it is sent.
async fn together(
    mut flight: Vec<Flying<'_>>,
    unsent: &mut Option<usize>,
) -> Vec<Result<Option<Vec<Row>>, Error>> {
    let mut answers: Vec<Option<Result<Option<Vec<Row>>, Error>>> =
        flight.iter().map(|_| None).collect();
    let mut first = true;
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
                            *unsent = Some(place);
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
    answers.into_iter().flatten().collect()
}
