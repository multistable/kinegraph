// SPDX-License-Identifier: Apache-2.0
//! The adapter passes the suites of its three ports.

use crate::place::{database, run};
use crate::store::store;

/// The adapter keeps to the port that keeps the runs.
///
/// Scenario: the port's suite is run over the adapter in a schema with runs' tables made in it, and nothing kept.
///
/// Expected behavior:
/// - it passes.
#[test]
fn it_keeps_to_the_port_of_the_runs() {
    let Some(place) = database("kept_runs") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let [space, other] = ["shop", "audit"].map(|space| space.parse().unwrap());

        assert_eq!(kept_runs::suite(&tables, &space, &other).await, Ok(()));
    });
}

/// The adapter keeps to the port that keeps what a live run goes on from, and to the port that keeps the runs.
///
/// Scenario: the live runs' suite is run over the adapter in a schema with runs' tables made in it, and nothing kept.
///
/// Expected behavior:
/// - it passes each of its clauses.
#[test]
fn it_keeps_to_the_port_of_the_live_runs() {
    let Some(place) = database("kept_live") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let [space, other] = ["shop", "audit"].map(|space| space.parse().unwrap());

        assert_eq!(kept_live_runs::suite(&tables, &space, &other).await, Ok(()));
    });
}

/// The adapter keeps to the port that reads back the starts that were written, and to the port that keeps the runs.
///
/// Scenario: the starts' suite is run over the adapter in a schema with runs' tables made in it, and nothing kept, with two spaces of which the first byte by byte comes last with each `-` left out, as the suite asks.
///
/// Expected behavior:
/// - it passes each of its clauses.
#[test]
fn it_keeps_to_the_port_of_the_starts() {
    let Some(place) = database("kept_starts") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let [space, other] = ["shop-z", "shopa"].map(|space| space.parse().unwrap());

        assert_eq!(kept_starts::suite(&tables, &space, &other).await, Ok(()));
    });
}
