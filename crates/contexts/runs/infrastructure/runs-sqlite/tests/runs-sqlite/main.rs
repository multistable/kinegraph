// SPDX-License-Identifier: Apache-2.0
//! The adapter's tests, over databases in memory and in files under cargo's own temporary folder: the three ports' suites, the store's runner, a start made in one transaction, a run's end, each write of the local runner's own port whole and two at once, what it answers where the database does not, what it reads back that the suites do not hold, and its tables.

extern crate sqlite as kinegraph_sqlite;

#[cfg(test)]
#[path = "shared/answer.rs"]
mod answer;
#[cfg(test)]
#[path = "../../../../../../utils/sqlite/tests/sqlite/damaging.rs"]
mod damaging;
#[cfg(test)]
mod ended;
#[cfg(test)]
mod files;
#[cfg(test)]
mod kept_at_once;
#[cfg(test)]
mod made;
#[cfg(test)]
#[path = "shared/nullable.rs"]
mod nullable;
#[cfg(test)]
mod order;
#[cfg(test)]
#[path = "../../../../../../utils/sqlite/tests/sqlite/racing.rs"]
mod racing;
#[cfg(test)]
#[path = "../../../../../../utils/sqlite/tests/sqlite/files.rs"]
mod shared;
#[cfg(test)]
mod suites;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod two_at_once;
#[cfg(test)]
mod two_of_a_run;
#[cfg(test)]
mod unavailable;
#[cfg(test)]
mod unreadable;
#[cfg(test)]
mod unreadable_live;
#[cfg(test)]
#[path = "shared/walked.rs"]
mod walked;
#[cfg(test)]
mod whole;
