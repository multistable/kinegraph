// SPDX-License-Identifier: Apache-2.0
//! The adapter's tests, over databases in memory and in files under cargo's own temporary folder: both ports' suites, the one step of a keep, the one state of a read, what it answers where the database does not, what it reads back that the suites do not hold, a deployment kept before deployments were kept whole, and its tables.

extern crate sqlite as kinegraph_sqlite;

#[cfg(test)]
mod answer;
#[cfg(test)]
#[path = "../../../../../../utils/sqlite/tests/sqlite/damaging.rs"]
mod damaging;
#[cfg(test)]
mod files;
#[cfg(test)]
mod kept;
#[cfg(test)]
mod older;
#[cfg(test)]
mod one_state;
#[cfg(test)]
mod one_step;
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
mod texts;
#[cfg(test)]
mod unavailable;
#[cfg(test)]
mod unreadable;
