// SPDX-License-Identifier: Apache-2.0
//! The adapter passes both ports' suites.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use access::Space;
use kept_deployments::KeptDeployments;

use crate::kept::{over, revision};
use crate::place::{database, run};
use crate::store::{shop, store};

/// Returns the space beside `shop` over which the suites are run.
fn audit() -> Space {
    "audit".parse().unwrap()
}

/// The adapter keeps to the port that keeps the deployments.
///
/// Scenario: the port's suite is run over the adapter in a schema with releases' tables made in it, and nothing kept.
///
/// Expected behavior:
/// - it passes.
#[test]
fn it_keeps_to_the_port_of_the_deployments() {
    let Some(place) = database("kept") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;

        assert_eq!(
            kept_deployments::suite(&tables, &shop(), &audit()).await,
            Ok(())
        );
    });
}

/// The adapter names the spaces in which something was deployed, and no other.
///
/// Scenario: in a schema with releases' tables, nothing is deployed and access's suite is run; then a deployment is kept in each of two spaces, two in the first, and it is run again.
///
/// Expected behavior:
/// - it passes with no space, and then with the two.
#[test]
fn it_names_the_spaces_deployed_in() {
    let Some(place) = database("spaces") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let made = revision("orders", 1, "{}", &[]);

        assert_eq!(
            deployed_spaces::suite(&tables, &BTreeSet::new()).await,
            Ok(())
        );
        for (space, after) in [(shop(), 0), (shop(), 1), (audit(), 0)] {
            assert_eq!(
                tables.keep(&space, &over(after, &[&made])).await,
                Ok(NonZeroU32::MIN.saturating_add(after))
            );
        }
        assert_eq!(
            deployed_spaces::suite(&tables, &BTreeSet::from([shop(), audit()])).await,
            Ok(())
        );
    });
}
