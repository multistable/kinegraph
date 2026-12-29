// SPDX-License-Identifier: Apache-2.0
//! The runner's module: every statement of `runs_runner`, the table of the store's runner, and no other table's. A store is one runner's (local §1, temporal §1): the first server that serves it writes its runner there, and the row, once written, is never changed. A store that keeps a run and names no runner was the local runner's, since until the move that makes the table only the local runner served a store, and a build before that move serves a store at the next version as it stands and writes runs into it with no runner's row (versions §3).

use postgres::{Connection, Fault, Pool, Row, Schema, fault};
use runs::ServerRunner;

use crate::asked::{Asked, Value, parameters, statements};
use crate::moves::Names;
use crate::store::keeps_a_run;

/// Whose a store is, as a server whose runner is the one that it names finds it: its own runner's, or another's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// The store is the server's own runner's: its runner is written there, by this server or by one before it.
    This,
    /// The store is another runner's: the other runner is written there, or a word that this build does not know, which is another runner's too.
    Other,
}

/// Writes `runner` as the store's runner where none is written, and returns whose the store then is, as a server whose runner is `runner` finds it: the row's `INSERT … ON CONFLICT DO NOTHING`, the row's reading, and the commit, in one call.
///
/// Where another server has written the row and not ended, the insert waits for that one's end, and the reading begins once the insert has ended: so of two servers that write their runners at once, the second finds the row that the first wrote, and the two agree on whose the store is. A word that is not one that [`ServerRunner::named`] reads is another runner's.
pub(crate) async fn runner_written(
    pool: &Pool,
    names: &Names,
    runner: ServerRunner,
) -> Result<Whose, Fault> {
    let asked = [
        Asked {
            text: format!(
                "INSERT INTO {table} (store, runner) VALUES (1, $1) \
                 ON CONFLICT (store) DO NOTHING",
                table = names.runner,
            ),
            values: vec![Value::text(runner.name())],
        },
        word(names),
    ];
    let parameters = parameters(&asked);
    let writing = pool.take().await?.write();
    let (_, answers) = writing.commit(&statements(&asked, &parameters)).await?;
    let written = written_word(answers.last())?.ok_or_else(|| Fault::Failed {
        sqlstate: None,
        said: "the store's runner was taken away as it was written".to_owned(),
    })?;
    Ok(whose(ServerRunner::named(&written), runner))
}

/// Returns whose the store in `schema` of the database that `connection` reaches is, as a server whose runner is `runner` finds it before it moves the store, or none where it names no runner and keeps no run, with the connection, clean: one read, of two calls. The first asks the catalog whether the tables of the runner and of the records are there; the second reads, of those that are, the runner's row and whether a run is kept, and ends the read. Where no runner is read, a store that keeps a run is the local runner's. A word that is not one that [`ServerRunner::named`] reads is another runner's.
///
/// The catalog is read as its table, `pg_class`, whose rows the read sees in its one state: a function that looks a name up, such as `to_regclass`, finds a table that another made after that state was taken, and the read then sees no row in it.
pub(crate) async fn runner_read(
    connection: Connection,
    schema: &Schema,
    runner: ServerRunner,
) -> Result<(Connection, Option<Whose>), Fault> {
    let names = Names::in_schema(schema);
    let looking = [Asked {
        text: "SELECT count(*) FILTER (WHERE relname = 'runs_runner') > 0, \
               count(*) FILTER (WHERE relname = 'runs_records') > 0 \
               FROM pg_catalog.pg_class WHERE relkind = 'r' AND relnamespace = \
               (SELECT oid FROM pg_catalog.pg_namespace WHERE nspname = $1)"
            .to_owned(),
        values: vec![Value::text(schema.name())],
    }];
    let there = parameters(&looking);
    let (reading, answers) = (connection.read())
        .send(&statements(&looking, &there))
        .await?;
    let (runner_there, records_there) = match answers.first().and_then(|rows| rows.first()) {
        Some(row) => (truth(row, 0)?, truth(row, 1)?),
        None => (false, false),
    };
    let asked: Vec<Asked<'_>> = (runner_there.then(|| word(&names)).into_iter())
        .chain(records_there.then(|| Asked {
            text: keeps_a_run(&names),
            values: Vec::new(),
        }))
        .collect();
    let values = parameters(&asked);
    let (connection, answers) = reading.commit(&statements(&asked, &values)).await?;
    let mut answers = answers.iter();
    let written = written_word(runner_there.then(|| answers.next()).flatten())?;
    let keeps_one = match answers.next().and_then(|rows| rows.first()) {
        Some(row) => truth(row, 0)?,
        None => false,
    };
    let its_runner = match written {
        Some(word) => ServerRunner::named(&word),
        None if keeps_one => Some(ServerRunner::Local),
        None => return Ok((connection, None)),
    };
    Ok((connection, Some(whose(its_runner, runner))))
}

/// Returns what asks for the word of the store's runner, whose answer [`written_word`] reads.
fn word(names: &Names) -> Asked<'static> {
    Asked {
        text: format!(
            "SELECT runner FROM {table} WHERE store = 1",
            table = names.runner,
        ),
        values: Vec::new(),
    }
}

/// Returns the word of the store's runner, from the answer of [`word`], or none where no row was read.
fn written_word(rows: Option<&Vec<Row>>) -> Result<Option<String>, Fault> {
    (rows.and_then(|rows| rows.first()))
        .map(|row| row.try_get(0).map_err(|error| fault(&error)))
        .transpose()
}

/// Returns the truth that `row` holds at `place`.
fn truth(row: &Row, place: usize) -> Result<bool, Fault> {
    row.try_get(place).map_err(|error| fault(&error))
}

/// Returns whose a store of the runner `named`, or of a word of no runner that this build knows, is, as a server whose runner is `runner` finds it.
fn whose(named: Option<ServerRunner>, runner: ServerRunner) -> Whose {
    if named == Some(runner) {
        Whose::This
    } else {
        Whose::Other
    }
}
