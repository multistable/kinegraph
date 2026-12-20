// SPDX-License-Identifier: Apache-2.0
//! What the answer of `whoami` writes.

use kinegraph_access::{Role, RoleInSpace, Whoami, WhoamiRole};
use serde_json::json;

/// The development identity is written where a role goes, as a credential for every space.
///
/// Scenario: the answer for the development identity, with one space in which something was deployed, is written as JSON.
///
/// Expected behavior:
/// - it is the principal `dev`, the space with the role `dev`, and `every_space` `dev`.
#[test]
fn the_development_identity_is_written_where_a_role_goes() {
    let answer = Whoami {
        principal: "dev".to_owned(),
        spaces: vec![RoleInSpace {
            space: "team-a".parse().unwrap(),
            role: WhoamiRole::Dev,
        }],
        every_space: Some(WhoamiRole::Dev),
    };

    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        json!({"principal": "dev", "spaces": [{"space": "team-a", "role": "dev"}], "every_space": "dev"})
    );
}

/// A credential for some spaces is written with its role in each, and with no `every_space`.
///
/// Scenario: the answer for a listed credential that gives `operator` in one space is written as JSON.
///
/// Expected behavior:
/// - it is the principal, the space with the role `operator`, and no `every_space`, not even as null.
#[test]
fn a_credential_for_some_spaces_has_no_every_space() {
    let answer = Whoami {
        principal: "listed:ci".to_owned(),
        spaces: vec![RoleInSpace {
            space: "team-a".parse().unwrap(),
            role: Role::Operator.into(),
        }],
        every_space: None,
    };

    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        json!({"principal": "listed:ci", "spaces": [{"space": "team-a", "role": "operator"}]})
    );
}
