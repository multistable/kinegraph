// SPDX-License-Identifier: Apache-2.0
//! What `deployment` replies: one deployment, whole, with its evidence, or `not_found` (API §4, §7.2; deployments §5).

use serde_json::json;

use crate::{MADE_BY, deployed, document, on_one_thread, read_back, tables};

/// A deployment read back is the one kept, with who made it, when, whether it pruned, its labels, its evidence and its changes; a number under which none was kept is `not_found`.
///
/// Scenario: in `shop`, where nothing was deployed, `orders` is deployed with the label `commit` and evidence that holds a list of one object, a text past ASCII and a number with a fraction; then `orders` again, with evidence of no member; deployments 1, 2 and 3 are asked for.
///
/// Expected behavior:
/// - 1 is replied to with status 200: its number, `made_by` the principal's name, `made_at` the instant given, `prune` false, its label, its evidence as the value given, and its change, `orders` added, as the deployment's reply gave it;
/// - 2 is written with evidence of no member, no label and no change;
/// - 3 is `not_found`, with status 404.
#[test]
fn a_deployment_read_back_is_the_one_kept_and_an_unknown_number_is_not_found() {
    let evidence =
        json!({"scenarios": [{"name": "refund", "passed": true}], "note": "é 𝄞", "seconds": 0.25});
    let first = json!({
        "workflows": [{"document": document("orders", &json!(1))}],
        "labels": {"commit": "4fc4313"},
        "evidence": evidence,
    });
    let second = json!({
        "workflows": [{"document": document("orders", &json!(1))}],
        "evidence": {},
    });

    on_one_thread(async {
        let kept = tables(None);
        let made = deployed(&kept, &first).await.json();
        deployed(&kept, &second).await;
        let one = read_back(&kept, &json!({"number": 1})).await;
        let two = read_back(&kept, &json!({"number": 2})).await;
        let three = read_back(&kept, &json!({"number": 3})).await;

        assert_eq!(one.status, 200, "{}", one.json());
        assert_eq!(
            one.json(),
            json!({
                "number": 1,
                "made_by": MADE_BY,
                "made_at": "2026-12-27T09:30:00.25Z",
                "prune": false,
                "labels": {"commit": "4fc4313"},
                "evidence": evidence,
                "changes": made["changes"],
            })
        );
        assert_eq!(
            two.json(),
            json!({
                "number": 2,
                "made_by": MADE_BY,
                "made_at": "2026-12-27T09:30:00.25Z",
                "prune": false,
                "evidence": {},
                "changes": [],
            })
        );
        assert_eq!(
            (three.status, three.problem().0),
            (404, "not_found".to_owned())
        );
    });
}

/// A deployment kept by a build before deployments were kept whole has no record of who made it, and is `not_found`, though its number is taken: a release before the first promises nothing of what an earlier build kept (versions, its opening).
///
/// Scenario: releases' tables in which deployment 1 of `shop` was planted by SQL as such a build kept it, its number alone; deployment 1 is asked for, and then `orders` is deployed.
///
/// Expected behavior:
/// - deployment 1 is `not_found`, with status 404;
/// - the deployment is numbered 2.
#[test]
fn a_deployment_kept_before_deployments_were_kept_whole_is_not_found() {
    on_one_thread(async {
        let kept = tables(Some(
            "INSERT INTO releases_deployments (space, number) VALUES ('shop', 1);",
        ));
        let old = read_back(&kept, &json!({"number": 1})).await;
        let made = deployed(
            &kept,
            &json!({"workflows": [{"document": document("orders", &json!(1))}]}),
        )
        .await;

        assert_eq!((old.status, old.problem().0), (404, "not_found".to_owned()));
        assert_eq!(made.json()["number"], 2);
    });
}
