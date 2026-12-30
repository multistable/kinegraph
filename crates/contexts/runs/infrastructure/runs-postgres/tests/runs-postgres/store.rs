// SPDX-License-Identifier: Apache-2.0
//! What the tests share beside `place`, which gives each test a schema of its own, and `made`, which gives what they keep: the adapter over that schema with runs' tables made in it, by both of its moves; what another tool writes there; the rows that a statement answers; and the runs that the tests ask for.

use std::net::TcpListener;
use std::sync::Arc;

use kinegraph_runs_postgres::{Tables, make_runner_table, make_tables};
use postgres::{Pool, Row, Schema};
use runs::{RunId, hashed};

use crate::place::{Place, moving, plain, said_to};

/// Returns the adapter over a database that is not there: that of `place` at a port that no program listens on, so that a call which asks the database anything answers that it is unavailable.
pub(crate) fn unreached(mut place: Place) -> Tables {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    place.host = "127.0.0.1".to_owned();
    place.port = listener.local_addr().unwrap().port();
    drop(listener);
    Tables::new(Arc::new(Pool::new(&place).unwrap()))
}

/// Returns runs' two moves for a store in `schema`, in their order.
pub(crate) fn moves(schema: &Schema) -> [String; 2] {
    [make_tables(schema), make_runner_table(schema)]
}

/// Makes runs' tables in the schema of `place`, by both of their moves, and returns a pool of its connections and the adapter over it.
pub(crate) async fn store(place: &Place) -> (Arc<Pool>, Tables) {
    let pool = Arc::new(Pool::new(place).unwrap());
    let moves = moves(&place.schema);
    moving(&pool, &place.schema, &moves.each_ref().map(String::as_str))
        .await
        .unwrap();
    (Arc::clone(&pool), Tables::new(pool))
}

/// Returns `text` with the schema of `place`, quoted, and a dot in the place of each `@`, and the schema alone in that of each `#`.
pub(crate) fn placed(place: &Place, text: &str) -> String {
    let quoted = place.schema.quoted();
    text.replace('@', &format!("{quoted}."))
        .replace('#', quoted)
}

/// Writes `texts`, each one statement, in the schema of `place` as [`placed`] writes them, one transaction for them all, as another tool does.
pub(crate) async fn planted(place: &Place, pool: &Pool, texts: &[&str]) {
    let texts: Vec<String> = texts.iter().map(|text| placed(place, text)).collect();
    said_to(pool, &texts.iter().map(String::as_str).collect::<Vec<_>>()).await;
}

/// Makes `table` pass over each row that is inserted into it, in the schema of `place`, as another tool's trigger may: the insert is answered as made, with no row of it written.
pub(crate) async fn passed_over(place: &Place, pool: &Pool, table: &str) {
    let passing = "CREATE FUNCTION @passing() RETURNS trigger LANGUAGE plpgsql \
                   AS $$ BEGIN RETURN NULL; END $$";
    let passed = format!(
        "CREATE TRIGGER passed BEFORE INSERT ON @{table} \
         FOR EACH ROW EXECUTE FUNCTION @passing()"
    );
    planted(place, pool, &[passing, &passed]).await;
}

/// Returns the rows that `text` answers, in a read of its own.
pub(crate) async fn rows(pool: &Pool, text: &str) -> Vec<Row> {
    let connection = pool.take().await.unwrap();
    let (_, answers) = connection.read().commit(&[plain(text)]).await.unwrap();
    answers.into_iter().next().unwrap()
}

/// Returns the first column of each row that `text` answers in the schema of `place`, as [`placed`] writes it, a text.
pub(crate) async fn texts(place: &Place, pool: &Pool, text: &str) -> Vec<String> {
    (rows(pool, &placed(place, text)).await.iter())
        .map(|row| row.get(0))
        .collect()
}

/// Returns the run `id`.
pub(crate) fn run_of(id: &str) -> RunId {
    RunId(id.to_owned())
}

/// Returns a text of `length` digits and letters that no compression shortens past half: the SHA-256 of one number after another, whose digits repeat nothing.
pub(crate) fn dense(length: usize) -> String {
    (0..=length / 64)
        .flat_map(|number| hashed(&number.to_string()).into_bytes())
        .take(length)
        .map(char::from)
        .collect()
}
