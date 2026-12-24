// SPDX-License-Identifier: Apache-2.0
//! The adapter's tests, over databases in memory and in files under cargo's own temporary folder: the port's suite, the one step of a start, what it answers where the database does not, what it reads back that the suite does not hold, and its tables.

extern crate sqlite as kinegraph_sqlite;

#[cfg(test)]
#[path = "../../../../../../utils/sqlite/tests/sqlite/damaging.rs"]
mod damaging;
#[cfg(test)]
mod files;
#[cfg(test)]
mod made;
#[cfg(test)]
mod one_step;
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
mod unavailable;
#[cfg(test)]
mod unreadable;
