// SPDX-License-Identifier: Apache-2.0
//! The crate's tests, over files under cargo's own temporary folder: a store reached, made and moved, each way in which it is refused, the store that a server serves as it starts, held before it is read, and the refusal of each way in which SQLite fails; and, over the database that `KINEGRAPH_TEST_POSTGRES_URL` names, each in a schema of its own, a `postgres` store reached, made, moved, served and refused, with the refusal of each way in which Postgres fails.

extern crate postgres as kinegraph_postgres;
extern crate sqlite as kinegraph_sqlite;

#[cfg(test)]
mod database;
#[cfg(test)]
mod database_refusals;
#[cfg(test)]
mod database_serving;
#[cfg(test)]
mod holding;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/journals.rs"]
mod journals;
#[cfg(test)]
mod migrating;
#[cfg(test)]
#[path = "../../../../utils/postgres/tests/postgres/place.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; these tests move a store through the crate, read no process of the database's, take no row by `first`, give no pool the limit `HURRIED`, and ask no call again"
)]
mod place;
#[cfg(test)]
mod refusals;
#[cfg(test)]
mod serving;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
mod shared;
