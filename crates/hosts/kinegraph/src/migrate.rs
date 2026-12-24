// SPDX-License-Identifier: Apache-2.0
//! The leaf `migrate`: the server's store, as its settings name it, moved forward by the program's moves (versions §3), and what it prints of it (command line §4).

use output::{Migrated, ProgramRefusal};
use settings::Settings;

/// Every move of the store, in their one order, each the text of its statements: a store's version is how many of them it holds, so the version of the store that this build is at is their count. Each context's tables stand in its adapter, which gives the move that makes them.
pub(crate) const MOVES: &[&str] = &[releases_sqlite::MAKE_TABLES];

/// Moves the store that `settings` name forward by [`MOVES`], and returns the leaf's result: `left`, the version that the store was left at, and `found`, the version that it was found at, none where no file was there and no move had been made of it, since the store was made here; where another made and moved it meanwhile, `found` is the version that the other left.
///
/// The program prints its lines, and `migrate` does not yet: it prints this result alone, as one line of JSON, which its line is to carry as `result` (command line §1).
///
/// # Errors
///
/// The program's refusal of the store's reason, made from what [`store::migrate`] gives.
pub(crate) fn migrated(settings: &Settings) -> Result<Migrated, ProgramRefusal> {
    let opened =
        store::migrate(settings.store(), MOVES, store::BUSY).map_err(ProgramRefusal::from)?;
    Ok(Migrated {
        left: opened.left,
        found: opened.found,
    })
}
