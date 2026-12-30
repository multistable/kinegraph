// SPDX-License-Identifier: Apache-2.0
//! Each call of the port that cannot reach the database answers that it is unavailable.

use super::kept;
use crate::answer::Answer;
use crate::place::{database, run};
use crate::store::{store, unreached};
use crate::walked::kit;

/// Each call of the port that finds no database answers that it is unavailable.
///
/// Scenario: in a schema as `kept` leaves it, what its tests ask is asked of an adapter whose pool's port no program listens on: each read, and each write, every one of which the store would keep.
///
/// Expected behavior:
/// - each answers that it is unavailable.
#[test]
fn each_live_call_with_no_database_to_reach_is_unavailable() {
    let (Some(place), Some(gone)) = (database("live_reached"), database("live_unreached")) else {
        return;
    };
    let unreached = unreached(gone);
    run(async {
        let (_, tables) = store(&place).await;
        let asks = kept(&tables, &kit()).await;

        assert_eq!(
            (asks.reads(&unreached).await, asks.writes(&unreached).await),
            ([Answer::Unavailable; 6], [Answer::Unavailable; 6])
        );
    });
}
