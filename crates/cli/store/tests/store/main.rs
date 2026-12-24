// SPDX-License-Identifier: Apache-2.0
//! The crate's tests, over files under cargo's own temporary folder: a store reached, made and moved, each way in which it is refused, and the refusal of each way in which SQLite fails.

#[cfg(test)]
mod migrating;
#[cfg(test)]
mod refusals;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
mod shared;
