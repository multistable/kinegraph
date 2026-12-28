// SPDX-License-Identifier: Apache-2.0
//! The tests' Postgres: the database that `KINEGRAPH_TEST_POSTGRES_URL` names, read into a `Database` that asks for no encryption, since that database offers none, with a schema of each test's own; and what the tests run their calls on.
//!
//! Where the variable is not set, or is empty, a test that needs the database says in one line that it was not run, naming the variable, and passes; where `GITHUB_ACTIONS` is set too, it fails, so that nothing is proven on no Postgres.

use std::future::{Future, poll_fn};
use std::io::Write as _;
use std::num::NonZeroUsize;
use std::pin::pin;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::Poll;
use std::time::Duration;

use kinegraph_postgres::{Connection, Database, Encryption, Pool, Row, Schema, Statement};

/// The variable that names the tests' Postgres.
const VARIABLE: &str = "KINEGRAPH_TEST_POSTGRES_URL";

/// How long a take of the tests waits, unless a test says otherwise: long enough for a machine under load, and a bound on a test that would wait for ever.
pub(crate) const PATIENT: Duration = Duration::from_secs(30);

/// How many schemas this process has named, so that each test's is its own.
static NAMED: AtomicU64 = AtomicU64::new(0);

/// Returns the tests' database with a schema of its own, named for `word`, dropped where it is there and made again; or none where the variable is not set, as the head of this file says.
pub(crate) fn database(word: &str) -> Option<Database> {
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
    Some(database)
}

/// Writes `line` to the test's standard error, where libtest leaves it uncaptured, so that a run shows it.
#[expect(
    clippy::disallowed_methods,
    reason = "a test that was not run says so where its runner shows it"
)]
fn said(line: &str) {
    let _ = writeln!(std::io::stderr(), "{line}");
}

/// Returns the database that `address` names, `postgresql://<user>@<host>:<port>/<database>`, with no encryption, no password, `schema`, two connections and the patient wait.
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
        wait: PATIENT,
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
    let mut connection = pool.take().await.unwrap();
    let answers = connection.read().commit(&[plain(text)]).await.unwrap();
    answers
        .into_iter()
        .next()
        .unwrap()
        .into_iter()
        .next()
        .unwrap()
}

/// Returns the process of the database that serves `connection`, in a transaction of its own.
pub(crate) async fn process(connection: &mut Connection) -> i32 {
    let answers = connection
        .read()
        .commit(&[plain("SELECT pg_catalog.pg_backend_pid()")])
        .await
        .unwrap();
    first(&answers).get(0)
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
