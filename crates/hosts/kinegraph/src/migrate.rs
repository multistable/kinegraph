// SPDX-License-Identifier: Apache-2.0
//! The leaf `migrate`: the server's store, as its settings name it, moved forward by the program's moves (versions §3), and what it prints of it (command line §4).

use output::ProgramRefusal;
use serde_json::{Map, Value};
use settings::Settings;

/// Every move of the store, in their one order, each the text of its statements: a store's version is how many of them it holds, so the version of the store that this build is at is their count. Each context's tables stand in its adapter, which gives the move that makes them.
pub(crate) const MOVES: &[&str] = &[releases_sqlite::MAKE_TABLES];

/// Moves the store that `settings` name forward by [`MOVES`], and returns the leaf's result as one line of JSON: `left`, the version that the store was left at, and `found`, the version that it was found at, left out where no file was there and no move had been made of it, since the store was made here; where another made and moved it meanwhile, `found` is the version that the other left.
///
/// This object is the leaf's result, which the line carries as `result` once the program prints lines (command line §1).
///
/// # Errors
///
/// The program's refusal of the store's reason, made from what [`store::migrate`] gives.
pub(crate) fn line(settings: &Settings) -> Result<String, ProgramRefusal> {
    let opened =
        store::migrate(settings.store(), MOVES, store::BUSY).map_err(ProgramRefusal::from)?;
    let mut result = Map::new();
    result.insert("left".to_owned(), Value::from(opened.left));
    if let Some(found) = opened.found {
        result.insert("found".to_owned(), Value::from(found));
    }
    Ok(Value::Object(result).to_string())
}
