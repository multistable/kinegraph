// SPDX-License-Identifier: Apache-2.0
//! The tests of the crate that names SQLite's library, over databases in memory and in files under cargo's own temporary folder: an opening and its settings, the version and the moves, and the two transactions.

#[cfg(test)]
mod files;
#[cfg(test)]
mod moving;
#[cfg(test)]
mod opening;
#[cfg(test)]
mod waiting;
#[cfg(test)]
mod writing;
