// SPDX-License-Identifier: Apache-2.0
//! A deployment, a plan or a deployment read back that what keeps the deployments does not let be answered: `unavailable` where it serves nothing, and `internal_error` where what it holds cannot be read back (API §4).

use serde_json::json;

use crate::keeping::{Fault, Keeping};
use crate::{deployed, document, on_one_thread, planned, read_back, stating, tables};

/// A live revision of a workflow whose name is not of its form, as no deployment writes one: what is live in `shop` cannot be read back.
const UNREADABLE: &str = "
INSERT INTO releases_revisions VALUES ('shop', 'Orders Two!', 'sha256:2222222222222222222222222222222222222222222222222222222222222222', '{}');
INSERT INTO releases_live VALUES ('shop', 'Orders Two!', 'sha256:2222222222222222222222222222222222222222222222222222222222222222');
INSERT INTO releases_deployments VALUES ('shop', 1);
INSERT INTO releases_made VALUES ('shop', 1, 'dev', 'not an instant', 0);
";

/// Where what keeps the deployments serves nothing, a deployment, a plan and a deployment read back are each `unavailable`, with no `Retry-After`, since asking again may be answered; where it cannot read back what it holds, `internal_error`, a fault of the server's own.
///
/// Scenario: in `shop`, a `deploy` and a `plan` that state `orders` by its document, and a `deployment` of the number 1, are each asked of what keeps the deployments where it serves no call; then of releases' tables, in which a live revision of a workflow whose name is not of its form, and deployment 1 made at a text that is no instant, were planted by SQL.
///
/// Expected behavior:
/// - over the first, each is replied to with status 503, `unavailable`, with no `Retry-After`;
/// - over the second, each with status 500, `internal_error`.
#[test]
fn a_store_that_does_not_serve_is_unavailable_and_one_that_cannot_read_back_is_internal_error() {
    let body = stating(&[document("orders", &json!(1))]);

    let number = json!({"number": 1});

    on_one_thread(async {
        let unserved = Keeping::with(Fault::Unavailable);
        let unreadable = tables(Some(UNREADABLE));
        let replies = [
            (deployed(&unserved, &body).await, 503, "unavailable"),
            (planned(&unserved, &body).await, 503, "unavailable"),
            (read_back(&unserved, &number).await, 503, "unavailable"),
            (deployed(&unreadable, &body).await, 500, "internal_error"),
            (planned(&unreadable, &body).await, 500, "internal_error"),
            (read_back(&unreadable, &number).await, 500, "internal_error"),
        ];

        for (reply, status, reason) in replies {
            assert_eq!(reply.status, status, "{}", reply.json());
            assert_eq!(reply.problem().0, reason);
            assert!(reply.headers.get("retry-after").is_none());
        }
    });
}
