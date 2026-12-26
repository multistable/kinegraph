// SPDX-License-Identifier: Apache-2.0
//! The runner's module: every statement of `runs_runner`, the table of the store's runner, and no other table's. A store is one runner's (local §1, temporal §1): the first server that serves it writes its runner there, and the row, once written, is never changed.

use runs::ServerRunner;
use sqlite::{Connection, Fault, fault};

/// Whose a store is, as a server whose runner is the one that it names finds it: its own runner's, or another's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// The store is the server's own runner's: its runner is written there, by this server or by one before it.
    This,
    /// The store is another runner's: the other runner is written there, or a word that this build does not know, which is another runner's too.
    Other,
}

/// Writes `runner` as the store's runner where none is written, and returns whose the store then is, as a server whose runner is `runner` finds it: one transaction that takes the write lock at its start, the row's `INSERT … ON CONFLICT DO NOTHING`, the row's reading, and the commit, four statements.
///
/// The transaction takes the write lock before it writes, and the row is read after the write, inside it: so of two servers that write their runners at once, the second finds the row that the first wrote, and the two agree on whose the store is. The word is read as its bytes, and a word that is not UTF-8, or not one that [`ServerRunner::named`] reads, is another runner's.
pub(crate) fn runner_written(
    connection: &mut Connection,
    runner: ServerRunner,
) -> Result<Whose, Fault> {
    let writing = sqlite::write(connection).map_err(|error| fault(&error))?;
    writing
        .execute(
            "INSERT INTO runs_runner (store, runner) VALUES (1, ?1) ON CONFLICT (store) DO NOTHING",
            [runner.name()],
        )
        .map_err(|error| fault(&error))?;
    let written: Vec<u8> = writing
        .query_row(
            "SELECT CAST(runner AS BLOB) FROM runs_runner WHERE store = 1",
            [],
            |row| row.get(0),
        )
        .map_err(|error| fault(&error))?;
    writing.commit().map_err(|error| fault(&error))?;
    let named = std::str::from_utf8(&written)
        .ok()
        .and_then(ServerRunner::named);
    Ok(if named == Some(runner) {
        Whose::This
    } else {
        Whose::Other
    })
}
