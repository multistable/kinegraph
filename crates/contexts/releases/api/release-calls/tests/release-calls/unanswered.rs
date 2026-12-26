// SPDX-License-Identifier: Apache-2.0
//! A deployment that what keeps the deployments does not let be made: `unavailable` where it serves nothing, and `internal_error` where what it holds cannot be read back (API §4).

use serde_json::json;

use crate::keeping::{Fault, Keeping};
use crate::{deployed, document, on_one_thread, stating, tables};

/// A live revision of a workflow whose name is not of its form, as no deployment writes one: what is live in `shop` cannot be read back.
const UNREADABLE: &str = "
INSERT INTO releases_revisions VALUES ('shop', 'Orders Two!', 'sha256:2222222222222222222222222222222222222222222222222222222222222222', '{}');
INSERT INTO releases_live VALUES ('shop', 'Orders Two!', 'sha256:2222222222222222222222222222222222222222222222222222222222222222');
";

/// Where what keeps the deployments serves nothing, a deployment is `unavailable`, with no `Retry-After`, since asking again may be answered; where it cannot read back what it holds, `internal_error`, a fault of the server's own.
///
/// Scenario: in `shop`, a `deploy` that states `orders` by its document is asked of what keeps the deployments where it serves no call; then of releases' tables, in which a live revision of a workflow whose name is not of its form was planted by SQL.
///
/// Expected behavior:
/// - the first is replied to with status 503, `unavailable`, with no `Retry-After`;
/// - the second with status 500, `internal_error`.
#[test]
fn a_store_that_does_not_serve_is_unavailable_and_one_that_cannot_read_back_is_internal_error() {
    let body = stating(&[document("orders", &json!(1))]);

    on_one_thread(async {
        let unserved = deployed(&Keeping::with(Fault::Unavailable), &body).await;
        let unreadable = deployed(&tables(Some(UNREADABLE)), &body).await;

        assert_eq!(unserved.status, 503, "{}", unserved.json());
        assert_eq!(unserved.problem().0, "unavailable");
        assert!(unserved.headers.get("retry-after").is_none());
        assert_eq!(unreadable.status, 500, "{}", unreadable.json());
        assert_eq!(unreadable.problem().0, "internal_error");
    });
}
