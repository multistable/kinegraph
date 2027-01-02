// SPDX-License-Identifier: Apache-2.0
//! What a deployment that is made replies, and one that a stage refuses (API §4, §7.2; deployments §5, §7, §8).

use at_once::at_once;
use deploying::{NotDeployed, deploy};
use graphs::WorkflowName;
use kept_deployments::KeptDeployments;
use releases::Deploy;
use serde_json::{Value, json};

use crate::{MADE_BY, deployed, document, made_at, on_one_thread, shop, stating, tables};

/// A first deployment is replied to with its number, 1, and a change for each workflow, each added with the revision that is live after it.
///
/// Scenario: in `shop`, where nothing was deployed, a `deploy` states the workflow `orders` by its document.
///
/// Expected behavior:
/// - it is replied to with status 200, as JSON;
/// - its number is 1, and its one change is `orders` added, with the digest of the revision that is live in the space after it.
#[test]
fn a_first_deployment_is_replied_to_with_its_number_and_each_workflow_added() {
    on_one_thread(async {
        let kept = tables(None);
        let reply = deployed(&kept, &stating(&[document("orders", &json!(1))])).await;

        assert_eq!(reply.status, 200, "{}", reply.json());
        assert_eq!(reply.headers["content-type"], "application/json");
        let reply = reply.json();
        assert_eq!(reply["number"], 1);
        let changes = reply["changes"].as_array().unwrap();
        assert_eq!(changes.len(), 1, "{reply}");
        assert_eq!(
            (&changes[0]["change"], &changes[0]["workflow"]),
            (&json!("added"), &json!("orders"))
        );
        let orders = WorkflowName::written("orders").unwrap();
        let live = kept.live_of(&shop(), &orders).await.unwrap();
        assert_eq!(changes[0]["revision"], json!(live.unwrap().as_str()));
    });
}

/// A deployment that states what is live already is numbered next, and makes no change (deployments §5, §7).
///
/// Scenario: in `shop`, the workflow `orders` is deployed by its document, and the same `deploy` is replied to again.
///
/// Expected behavior:
/// - the second is replied to with status 200, the number 2 and no change.
#[test]
fn a_deployment_that_states_what_is_live_is_numbered_next_and_changes_nothing() {
    on_one_thread(async {
        let kept = tables(None);
        let body = stating(&[document("orders", &json!(1))]);
        let first = deployed(&kept, &body).await;
        let second = deployed(&kept, &body).await;

        assert_eq!(first.status, 200, "{}", first.json());
        assert_eq!(
            (second.status, second.json()),
            (200, json!({"number": 2, "changes": []}))
        );
    });
}

/// Returns the refusal that `deploy` answers `body` in `shop` over releases' tables where nothing was deployed, written as JSON; null where it answers none.
pub(crate) fn refused_by_the_use_case(body: &Value) -> Value {
    let kept = tables(None);
    let body: Deploy = serde_json::from_value(body.clone()).unwrap();
    match at_once(deploy(&kept, &shop(), &body, MADE_BY, made_at())).unwrap() {
        Err(NotDeployed::Refused(refusal)) => serde_json::to_value(refusal).unwrap(),
        Ok(_) | Err(NotDeployed::Unavailable | NotDeployed::Unreadable) => Value::Null,
    }
}

/// A deployment that a stage refuses is `deployment_refused`, with the refusal whole as its details: its stage and its reasons (deployments §8).
///
/// Scenario: in `shop`, where nothing was deployed, a `deploy` states `orders` twice, by two documents; another states `orders` by a document whose edge leads to a node that it does not have.
///
/// Expected behavior:
/// - each is replied to with status 422, `deployment_refused`;
/// - the first's details are the refusal at the stage `given`, for `name_twice`; the second's at the stage `alone`, for `document_refused`;
/// - each's details are the refusal that the use case answers the same body, written whole.
#[test]
fn a_refused_deployment_is_deployment_refused_with_its_stage_and_reasons() {
    let mut broken = document("orders", &json!(1));
    broken["edges"] = json!([{"from": "start", "to": "nowhere"}]);
    let twice = stating(&[document("orders", &json!(1)), document("orders", &json!(2))]);
    let alone = stating(&[broken]);

    on_one_thread(async {
        for (body, stage, reason) in [
            (&twice, "given", "name_twice"),
            (&alone, "alone", "document_refused"),
        ] {
            let reply = deployed(&tables(None), body).await;

            assert_eq!(reply.status, 422, "{}", reply.json());
            let (said, details) = reply.problem();
            assert_eq!(said, "deployment_refused");
            assert_eq!(
                (&details["stage"], &details["reasons"][0]["reason"]),
                (&json!(stage), &json!(reason)),
                "{details}"
            );
            assert_eq!(details, refused_by_the_use_case(body));
        }
    });
}
