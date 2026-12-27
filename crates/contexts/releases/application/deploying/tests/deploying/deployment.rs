// SPDX-License-Identifier: Apache-2.0
//! `deployment` reads one deployment of a space back by its number, as it was kept (deployments §5; API §7.2).

use std::num::NonZeroU32;

use at_once::at_once;
use kinegraph_deploying::{NotAnswered, deployment};
use kinegraph_kept_deployments::KeptDeployments;
use releases::{Deployment, DeploymentBody};
use serde_json::json;

use crate::deploy::{MADE_BY, body, by_document, deployed, made_at};
use crate::keeping::{Fault, Keeping};
use crate::{document, shop};

/// Returns what `deployment` answers for the number `number` in `shop` of `adapter`.
fn asked(adapter: &impl KeptDeployments, number: u32) -> Result<Deployment, NotAnswered> {
    let body = DeploymentBody {
        number: NonZeroU32::new(number).unwrap(),
    };
    at_once(deployment(adapter, &shop(), &body)).unwrap()
}

/// A deployment read back is the one kept under its number, and a number under which none was kept is not found.
///
/// Scenario: in `shop`, `orders` is deployed, then `orders` that gives 2; deployments 1, 2 and 3 are asked for; and deployment 1 of an adapter that is unavailable at every call, and of one that cannot read at every call.
///
/// Expected behavior:
/// - 1 is read back with `orders` added and 2 with `orders` changed, each as it was made, by `listed:ci` at the instant given;
/// - 3 is `NotFound`;
/// - the two adapters are `Unavailable` and `Unreadable`.
#[test]
fn a_deployment_read_back_is_the_one_kept_and_an_unknown_number_is_not_found() {
    let adapter = Keeping::default();
    let first = deployed(
        &adapter,
        &body(vec![by_document(&document("orders", &json!(1)))], &[]),
    )
    .unwrap();
    let second = deployed(
        &adapter,
        &body(vec![by_document(&document("orders", &json!(2)))], &[]),
    )
    .unwrap();

    let read: Vec<_> = [1, 2, 3].map(|number| asked(&adapter, number)).into();

    let whole = |number, changes| Deployment {
        number,
        made_by: MADE_BY.to_owned(),
        made_at: made_at(),
        prune: false,
        labels: releases::Labels::default(),
        evidence: None,
        changes,
    };
    assert_eq!(
        read,
        vec![
            Ok(whole(first.number, first.changes)),
            Ok(whole(second.number, second.changes)),
            Err(NotAnswered::NotFound),
        ]
    );
    assert_eq!(
        asked(&Keeping::with(Fault::Unavailable), 1),
        Err(NotAnswered::Unavailable)
    );
    assert_eq!(
        asked(&Keeping::with(Fault::Unreadable), 1),
        Err(NotAnswered::Unreadable)
    );
}
