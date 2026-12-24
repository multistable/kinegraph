// SPDX-License-Identifier: Apache-2.0
//! `live_revision` answers the digest of one workflow's live revision in a space, or none where it has none (deployments §1).

use at_once::at_once;
use kinegraph_deploying::{NotRead, live_revision};
use kinegraph_graphs::WorkflowName;
use serde_json::json;

use crate::keeping::{Fault, Keeping};
use crate::{deploy, document, kept, shop};

/// Returns the workflow's name `name`.
fn name(name: &str) -> WorkflowName {
    WorkflowName::written(name).unwrap()
}

/// A workflow's live revision is the one that the last deployment to state it made live, and a workflow with none answers none, in its own space and in another.
///
/// Scenario: in `shop`, a revision of `refunds` that gives 1 and one of `orders` are deployed, then one of `refunds` that gives 2; `live_revision` is asked for `refunds`, for `orders`, for `returns`, never deployed, and for `refunds` in `north`, where nothing was.
///
/// Expected behavior:
/// - `refunds` answers the digest of its second revision, and `orders` that of its one;
/// - `returns`, and `refunds` in `north`, answer none.
#[test]
fn a_workflow_s_live_revision_is_the_one_that_its_last_deployment_made_live() {
    let adapter = Keeping::default();
    let first = kept("refunds", &document("refunds", &json!(1)).to_string(), &[]);
    let orders = kept("orders", &document("orders", &json!(1)).to_string(), &[]);
    let later = kept("refunds", &document("refunds", &json!(2)).to_string(), &[]);
    deploy(&adapter, &shop(), &[first, orders.clone()]);
    deploy(&adapter, &shop(), std::slice::from_ref(&later));
    let north = "north".parse().unwrap();
    let ask = |space, workflow: &str| at_once(live_revision(&adapter, space, &name(workflow)));

    assert_eq!(
        [
            ask(&shop(), "refunds"),
            ask(&shop(), "orders"),
            ask(&shop(), "returns"),
            ask(&north, "refunds"),
        ],
        [
            Some(Ok(Some(later.digest))),
            Some(Ok(Some(orders.digest))),
            Some(Ok(None)),
            Some(Ok(None)),
        ]
    );
}

/// What keeps the deployments answers as it can: unavailable where it did not serve the call, unreadable where it cannot read what it holds.
///
/// Scenario: `live_revision` is asked for `refunds` in `shop` of an adapter that is unavailable at every call, and of one that cannot read what it keeps at every call.
///
/// Expected behavior:
/// - the first is `Unavailable`, the second `Unreadable`.
#[test]
fn a_store_that_does_not_answer_gives_no_live_revision() {
    let refunds = name("refunds");
    let ask = |fault| at_once(live_revision(&Keeping::with(fault), &shop(), &refunds));

    assert_eq!(
        [ask(Fault::Unavailable), ask(Fault::Unreadable)],
        [
            Some(Err(NotRead::Unavailable)),
            Some(Err(NotRead::Unreadable))
        ]
    );
}
