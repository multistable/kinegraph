// SPDX-License-Identifier: Apache-2.0
//! The crate's tests, over files under cargo's own temporary folder: a store reached, made and moved, each way in which it is refused, the store that a server serves as it starts, held before it is read, and the refusal of each way in which SQLite fails.

extern crate sqlite as kinegraph_sqlite;

#[cfg(test)]
mod holding;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/journals.rs"]
mod journals;
#[cfg(test)]
mod migrating;
#[cfg(test)]
mod refusals;
#[cfg(test)]
mod serving;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
mod shared;
