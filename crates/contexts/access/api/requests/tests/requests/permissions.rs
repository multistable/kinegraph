// SPDX-License-Identifier: Apache-2.0
//! A2: no permission, no change. A request whose principal's role does not hold the permission that it needs is `forbidden`, with the permission and the role, and its body is not read; one whose role holds it passes (principals §7).

use access::{Permission, Role};
use output::Reason;
use principals::holds;
use serde_json::json;

use crate::served::{Asked, For, OWN, PLANTED, address, bearers, in_production, problem_of};

/// Every call in a space, asked by a credential of each role for its space and for every space, passes where the role holds its permission, and is otherwise `forbidden` with both, whatever its body.
///
/// Scenario: each planted call, one for each permission, is asked in `north` with the listed credential of each role for `north` and for every space and with the signed ones, once with an empty body and once with a body past the call's bound and named as text.
///
/// Expected behavior:
/// - where the table of principals §3 gives the role the permission, the empty body passes, named by the principal, and the other is refused for its body;
/// - where it does not, both are `forbidden`, with the permission's name and the role's, and the same bytes: the body was not read.
#[test]
fn every_role_is_judged_by_the_table_over_every_call() {
    for permission in Permission::ALL {
        for role in Role::ALL {
            for credential in [For::Own, For::Every]
                .map(|spaces| bearers(role, spaces))
                .concat()
            {
                let asked =
                    Asked::post(&address(OWN, permission)).with("authorization", &credential);
                let empty = in_production(&asked).unwrap();
                let past = in_production(
                    &asked
                        .with("content-type", "text/plain")
                        .body(vec![b'x'; PLANTED + 1]),
                )
                .unwrap();

                if holds(role, permission) {
                    assert_eq!(empty.status, 200);
                    assert_eq!(empty.json()["space"], json!(OWN), "{role:?} {permission:?}");
                    assert_eq!(problem_of(&past), Some(Reason::UnsupportedMediaType));
                } else {
                    assert_eq!(problem_of(&empty), Some(Reason::Forbidden));
                    assert_eq!(
                        empty.json()["details"],
                        json!({"permission": permission, "role": role}),
                        "{role:?} {permission:?}"
                    );
                    assert_eq!(past, empty);
                }
            }
        }
    }
}

/// A call outside every space that needs a permission is made by a credential for every space whose role holds it; any other is `forbidden`, with the role where the credential is for every space.
///
/// Scenario: the metrics, which need `read`, are asked with the listed credential of each role for every space and for `north`, and with the signed ones.
///
/// Expected behavior:
/// - viewer, operator and admin for every space pass;
/// - the worker for every space is forbidden `read`, with its role;
/// - each credential for `north` is forbidden `read`, with no role.
#[test]
fn a_call_outside_every_space_is_judged_by_the_role_in_every_space() {
    let asked = |credential: &str| {
        in_production(&Asked::get("/metrics").with("authorization", credential)).unwrap()
    };
    for role in Role::ALL {
        let own = bearers(role, For::Own);
        for (every, own) in bearers(role, For::Every).iter().zip(&own) {
            let (every, own) = (asked(every), asked(own));

            if holds(role, Permission::Read) {
                assert_eq!(every.status, 200, "{role:?}");
            } else {
                assert_eq!(problem_of(&every), Some(Reason::Forbidden));
                assert_eq!(
                    every.json()["details"],
                    json!({"permission": "read", "role": role})
                );
            }
            assert_eq!(problem_of(&own), Some(Reason::Forbidden));
            assert_eq!(own.json()["details"], json!({"permission": "read"}));
        }
    }
}
