// SPDX-License-Identifier: Apache-2.0
//! What a plan replies: the changes that its deployment would make, or the refusal that it would get, each with status 200, and nothing kept (API §7.2; deployments §6, law D4).

use serde_json::json;

use crate::deploys::refused_by_the_use_case;
use crate::{deployed, document, on_one_thread, planned, read_back, stating, tables};

/// A plan is replied to with the changes that the deployment given the same then makes, and changes nothing: no deployment is kept and no number taken.
///
/// Scenario: in `shop`, where `orders` is live under deployment 1, a pruning body that states `refunds` alone is planned; deployment 2 is asked for; then the body is deployed.
///
/// Expected behavior:
/// - the plan is replied to with status 200 and `changes` alone: `orders` retired, with no revision, and `refunds` added;
/// - deployment 2 is `not_found`, with status 404;
/// - the deployment is numbered 2, and its changes are the plan's.
#[test]
fn a_plan_shows_the_changes_that_its_deployment_then_makes_and_keeps_nothing() {
    let body = json!({
        "workflows": [{"document": document("refunds", &json!(1))}],
        "prune": true,
    });

    on_one_thread(async {
        let kept = tables(None);
        deployed(&kept, &stating(&[document("orders", &json!(1))])).await;
        let plan = planned(&kept, &body).await;
        let unkept = read_back(&kept, &json!({"number": 2})).await;
        let made = deployed(&kept, &body).await;

        assert_eq!(plan.status, 200, "{}", plan.json());
        let shown = plan.json();
        let changes = shown["changes"].as_array().unwrap();
        assert_eq!(shown.as_object().unwrap().len(), 1, "{shown}");
        assert_eq!(
            changes[0],
            json!({"change": "retired", "workflow": "orders"})
        );
        assert_eq!(
            (&changes[1]["change"], &changes[1]["workflow"]),
            (&json!("added"), &json!("refunds"))
        );
        assert_eq!(
            (unkept.status, unkept.problem().0),
            (404, "not_found".to_owned())
        );
        assert_eq!(made.json(), json!({"number": 2, "changes": changes}));
    });
}

/// A plan whose deployment a stage would refuse is replied to with status 200 and the refusal, the very object that `deployment_refused` carries as its details (API §7.2).
///
/// Scenario: in `shop`, where nothing was deployed, a body that states `orders` twice is planned, and then deployed.
///
/// Expected behavior:
/// - the plan is replied to with status 200 and `refusal` alone, at the stage `given`, for `name_twice`;
/// - the refusal is the one that the use case answers the same body, and the deployment's details, written whole.
#[test]
fn a_refused_plan_is_answered_200_with_its_refusal() {
    let twice = stating(&[document("orders", &json!(1)), document("orders", &json!(2))]);

    on_one_thread(async {
        let kept = tables(None);
        let plan = planned(&kept, &twice).await;
        let deployment = deployed(&kept, &twice).await;

        assert_eq!(plan.status, 200, "{}", plan.json());
        let shown = plan.json();
        assert_eq!(shown.as_object().unwrap().len(), 1, "{shown}");
        assert_eq!(
            (
                &shown["refusal"]["stage"],
                &shown["refusal"]["reasons"][0]["reason"]
            ),
            (&json!("given"), &json!("name_twice"))
        );
        assert_eq!(shown["refusal"], refused_by_the_use_case(&twice));
        assert_eq!(shown["refusal"], deployment.problem().1);
    });
}
