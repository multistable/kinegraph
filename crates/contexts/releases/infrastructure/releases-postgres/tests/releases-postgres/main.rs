// SPDX-License-Identifier: Apache-2.0
//! The adapter's tests, over the database that `KINEGRAPH_TEST_POSTGRES_URL` names, each in a schema of its own: both ports' suites, the one step of a keep, the one state of a read, what it answers where the database does not serve it or what it holds cannot be read back, what it reads back that the suites do not hold, a deployment with no row of who made it, and its tables.

extern crate postgres as kinegraph_postgres;

#[cfg(test)]
mod answers;
#[cfg(test)]
mod older;
#[cfg(test)]
mod one_state;
#[cfg(test)]
mod one_step;
#[cfg(test)]
#[path = "../../../../../../utils/postgres/tests/postgres/place.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; these tests read no connection's process, and take rows by a function of their own"
)]
mod place;
#[cfg(test)]
mod store;
#[cfg(test)]
mod suites;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod texts;
#[cfg(test)]
mod unavailable;
#[cfg(test)]
mod unreadable;
#[cfg(test)]
mod waiting;
