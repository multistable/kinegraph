// SPDX-License-Identifier: Apache-2.0
//! The leaf `migrate`: the server's store, as its settings name it, moved forward by the program's moves (versions §3), and what it prints of it or of its refusal (command line §4, §5).

use output::StoreRefusal;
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
/// The store's refusal, as [`store::migrate`] gives it.
pub(crate) fn line(settings: &Settings) -> Result<String, StoreRefusal> {
    let opened = store::migrate(settings.store(), MOVES, store::BUSY)?;
    let mut result = Map::new();
    result.insert("left".to_owned(), Value::from(opened.left));
    if let Some(found) = opened.found {
        result.insert("found".to_owned(), Value::from(found));
    }
    Ok(Value::Object(result).to_string())
}

/// Returns what the program says of `refusal` on standard error: its reason, its details as JSON, and its fix.
pub(crate) fn said(refusal: &StoreRefusal) -> String {
    let details = match refusal {
        StoreRefusal::Refused(refused) => serde_json::to_string(refused),
        StoreRefusal::Unreachable(unreachable) => serde_json::to_string(unreachable),
    };
    let details = details.unwrap_or_default();
    format!("{} {details}: {}", refusal.reason(), refusal.fix())
}

#[cfg(test)]
mod tests {
    use output::{StoreRefusal, StoreUnreachable};

    use super::said;

    /// What the program says of a store that does not answer is its reason, what the system said, and that the same invocation is to be given again.
    ///
    /// Scenario: the program says the refusal of a store that does not answer, for a disk's fault of input and output.
    ///
    /// Expected behavior:
    /// - it is `store_unreachable`, its details with what the system said, and the fix to give the same invocation again once the store answers.
    #[test]
    fn a_store_that_does_not_answer_is_said_with_its_fix() {
        let refusal = StoreRefusal::Unreachable(StoreUnreachable {
            why: "disk I/O error".to_owned(),
        });

        assert_eq!(
            said(&refusal),
            r#"store_unreachable {"why":"disk I/O error"}: Give the same invocation again once the store that the settings name answers."#
        );
    }
}
