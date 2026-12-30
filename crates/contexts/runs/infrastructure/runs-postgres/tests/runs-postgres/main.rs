// SPDX-License-Identifier: Apache-2.0
//! The adapter's tests, over the database that `KINEGRAPH_TEST_POSTGRES_URL` names, each in a schema of its own: the three ports' suites, the store's runner, a start's key, the one step of a start and of a write and that each is kept all or none, the one state of a read, a run's end, what it answers where the database does not serve it or what it holds cannot be read back, what it reads back that the suites do not hold, the texts that the database refuses, and its tables; and, in `live`, the same of the local runner's own port.

extern crate postgres as kinegraph_postgres;

#[cfg(test)]
mod all_or_none;
#[cfg(test)]
#[path = "../../../runs-sqlite/tests/runs-sqlite/shared/answer.rs"]
mod answer;
#[cfg(test)]
mod answers;
#[cfg(test)]
mod ended;
#[cfg(test)]
mod keys;
#[cfg(test)]
mod live;
#[cfg(test)]
#[path = "../../../../../../utils/postgres/tests/postgres/losing.rs"]
mod losing;
#[cfg(test)]
#[path = "../../../runs-sqlite/tests/runs-sqlite/made.rs"]
mod made;
#[cfg(test)]
#[path = "../../../runs-sqlite/tests/runs-sqlite/shared/nullable.rs"]
mod nullable;
#[cfg(test)]
mod one_state;
#[cfg(test)]
mod one_step;
#[cfg(test)]
#[path = "../../../../../../utils/postgres/tests/postgres/place.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; these tests take the rows of an answer themselves, give no pool the limit `HURRIED`, and ask no call again"
)]
mod place;
#[cfg(test)]
mod read_back;
#[cfg(test)]
#[path = "../../../../../../utils/postgres/tests/postgres/relay.rs"]
mod relay;
#[cfg(test)]
mod runner;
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
#[path = "../../../../../../utils/postgres/tests/postgres/waiting.rs"]
mod waiting;
#[cfg(test)]
#[path = "../../../runs-sqlite/tests/runs-sqlite/shared/walked.rs"]
mod walked;
