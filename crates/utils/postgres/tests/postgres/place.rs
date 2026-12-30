// SPDX-License-Identifier: Apache-2.0
//! The tests' Postgres: the database that `KINEGRAPH_TEST_POSTGRES_URL` names, read into a `Database` that asks for no encryption, since that database offers none, with a schema of each test's own; and what the tests run their calls on.
//!
//! Each test's schema is dropped as the test ends, where it passed; one that failed leaves its schema to be read.
//!
//! Where the variable is not set, or is empty, a test that needs the database says in one line that it was not run, naming the variable, and passes; where `GITHUB_ACTIONS` is set too, it fails, so that nothing is proven on no Postgres.

use std::future::{Future, poll_fn};
use std::io::Write as _;
use std::num::NonZeroUsize;
use std::ops::{Deref, DerefMut};
use std::pin::pin;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::Poll;
use std::thread;
use std::time::Duration;

use kinegraph_postgres::{
    Connection, Database, Encryption, Fault, Found, Moved, Pool, Row, Schema, Statement, forward,
    found,
};
use tokio::time::Instant;

/// The variable that names the tests' Postgres.
const VARIABLE: &str = "KINEGRAPH_TEST_POSTGRES_URL";

/// How long one call of the tests may take, unless a test says otherwise: long enough for a machine under load, and a bound on a test that would wait for ever.
pub(crate) const PATIENT: Duration = Duration::from_secs(30);

/// The limit of the pools whose calls are given up.
pub(crate) const HURRIED: Duration = Duration::from_millis(800);

/// How many schemas this process has named, so that each test's is its own.
static NAMED: AtomicU64 = AtomicU64::new(0);

/// The tests' database, with a schema of the test's own, which a test may change as it reads it; the schema is dropped as it ends, where the test passed.
pub(crate) struct Place {
    /// The database, as the test changes it.
    database: Database,
    /// The database in which the schema was made, as it was made.
    made: Database,
}

impl Deref for Place {
    type Target = Database;

    fn deref(&self) -> &Database {
        &self.database
    }
}

impl DerefMut for Place {
    fn deref_mut(&mut self) -> &mut Database {
        &mut self.database
    }
}

impl Drop for Place {
    /// Drops the test's schema where the test passed, and leaves it where the test failed, to be read.
    fn drop(&mut self) {
        if thread::panicking() {
            return;
        }
        let made = &self.made;
        run(async {
            let pool = Pool::new(made).unwrap();
            said_to(
                &pool,
                &[&format!(
                    "DROP SCHEMA IF EXISTS {} CASCADE",
                    made.schema.quoted()
                )],
            )
            .await;
        });
    }
}

/// Returns the tests' database with a schema of its own, named for `word`, dropped where it is there and made again; or none where the variable is not set, as the head of this file says.
pub(crate) fn database(word: &str) -> Option<Place> {
    let address = std::env::var(VARIABLE).ok().filter(|text| !text.is_empty());
    let Some(address) = address else {
        assert!(
            std::env::var_os("GITHUB_ACTIONS").is_none(),
            "{VARIABLE} is not set: CI runs every test of a store on Postgres"
        );
        said(&format!("not run: {VARIABLE} names no Postgres"));
        return None;
    };
    let number = NAMED.fetch_add(1, Ordering::Relaxed);
    let name = format!("kinegraph_{word}_{}_{number}", process::id());
    let database = read(&address, Schema::named(&name).unwrap());
    run(async {
        let pool = Pool::new(&database).unwrap();
        let quoted = database.schema.quoted();
        said_to(
            &pool,
            &[
                &format!("DROP SCHEMA IF EXISTS {quoted} CASCADE"),
                &format!("CREATE SCHEMA {quoted}"),
            ],
        )
        .await;
    });
    Some(Place {
        made: database.clone(),
        database,
    })
}

/// Writes `line` to the test's standard error, where libtest leaves it uncaptured, so that a run shows it.
#[expect(
    clippy::disallowed_methods,
    reason = "a test that was not run says so where its runner shows it"
)]
fn said(line: &str) {
    let _ = writeln!(std::io::stderr(), "{line}");
}

/// Returns the database that `address` names, `postgresql://<user>@<host>:<port>/<database>`, with no encryption, no password, `schema`, two connections and the patient limit.
fn read(address: &str, schema: Schema) -> Database {
    let rest = address
        .strip_prefix("postgresql://")
        .or_else(|| address.strip_prefix("postgres://"))
        .unwrap();
    let (user, rest) = rest.split_once('@').unwrap();
    let (place, name) = rest.split_once('/').unwrap();
    let (host, port) = place.rsplit_once(':').unwrap();
    let name = name.split_once('?').map_or(name, |(name, _)| name);
    Database {
        user: user.to_owned(),
        host: host.to_owned(),
        port: port.parse().unwrap(),
        name: name.to_owned(),
        encryption: Encryption::Disabled,
        password_file: None,
        schema,
        connections: NonZeroUsize::new(2).unwrap(),
        limit: PATIENT,
    }
}

/// Returns what `future` gives, run to its end on a runtime of one thread with its clock and its sockets.
pub(crate) fn run<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// Returns what `asking` gives, asked again where it was given up at its pool's limit, until [`PATIENT`] has passed.
pub(crate) async fn asked_again<T>(asking: impl AsyncFn() -> Result<T, Fault>) -> T {
    let until = Instant::now() + PATIENT;
    loop {
        match asking().await {
            Ok(given) => return given,
            Err(fault) => assert_eq!(fault, Fault::Waited),
        }
        assert!(
            Instant::now() < until,
            "given up at each ask of {PATIENT:?}"
        );
    }
}

/// Returns a connection of `pool`, taken again where the take was given up, as [`asked_again`] has it.
pub(crate) async fn taken(pool: &Pool) -> Connection {
    asked_again(|| pool.take()).await
}

/// Commits `texts`, each one statement with no parameter, in one transaction on a connection of `pool`.
pub(crate) async fn said_to(pool: &Pool, texts: &[&str]) {
    let statements: Vec<Statement<'_>> = texts.iter().map(|text| plain(text)).collect();
    pool.take()
        .await
        .unwrap()
        .write()
        .commit(&statements)
        .await
        .unwrap();
}

/// Returns `text` as a statement with no parameter.
pub(crate) const fn plain(text: &str) -> Statement<'_> {
    Statement {
        text,
        parameters: &[],
    }
}

/// Returns the first row that `text`, a statement with no parameter, answers, committed in a transaction of its own on a connection of `pool`.
pub(crate) async fn row(pool: &Pool, text: &str) -> Row {
    let connection = pool.take().await.unwrap();
    let (_, answers) = connection.read().commit(&[plain(text)]).await.unwrap();
    answers
        .into_iter()
        .next()
        .unwrap()
        .into_iter()
        .next()
        .unwrap()
}

/// Returns the process of the database that serves `connection`, in a transaction of its own, with the connection.
pub(crate) async fn process(connection: Connection) -> (Connection, i32) {
    let (connection, answers) = connection
        .read()
        .commit(&[plain("SELECT pg_catalog.pg_backend_pid()")])
        .await
        .unwrap();
    let process = first(&answers).get(0);
    (connection, process)
}

/// Returns what stands in `schema`, read on a connection of `pool`.
pub(crate) async fn stands(pool: &Pool, schema: &Schema) -> Result<Found, Fault> {
    found(pool.take().await.unwrap(), schema)
        .await
        .map(|(_, stands)| stands)
}

/// Moves the store in `schema` forward by `moves`, on a connection of `pool`.
pub(crate) async fn moving(pool: &Pool, schema: &Schema, moves: &[&str]) -> Result<Moved, Fault> {
    forward(pool.take().await.unwrap(), schema, moves)
        .await
        .map(|(_, moved)| moved)
}

/// Returns the first row of the first statement's answers.
pub(crate) fn first(answers: &[Vec<Row>]) -> &Row {
    &answers[0][0]
}

/// Returns what `left` and `right` give, each polled in turn until both have given it, on the task that awaits them.
pub(crate) async fn both<A: Future, B: Future>(left: A, right: B) -> (A::Output, B::Output) {
    let (mut left, mut right) = (pin!(left), pin!(right));
    let (mut gave_left, mut gave_right) = (None, None);
    poll_fn(|context| {
        if gave_left.is_none()
            && let Poll::Ready(given) = left.as_mut().poll(context)
        {
            gave_left = Some(given);
        }
        if gave_right.is_none()
            && let Poll::Ready(given) = right.as_mut().poll(context)
        {
            gave_right = Some(given);
        }
        if gave_left.is_some() && gave_right.is_some() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    (gave_left.unwrap(), gave_right.unwrap())
}
