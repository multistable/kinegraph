// SPDX-License-Identifier: Apache-2.0
//! What the answer of `whoami` writes.

use std::collections::{BTreeMap, BTreeSet};

use kinegraph_access::{Role, Space, Whoami, WhoamiRole};
use serde_json::json;

/// Returns a space by its name, or none where the name is no space's.
fn space(name: &str) -> Option<Space> {
    name.parse().ok()
}

/// The development identity is written where a role goes, as a credential for every space is, in `every_space` and in each space.
///
/// Scenario: the answer for the development identity, with two spaces in which something was deployed, is written as JSON.
///
/// Expected behavior:
/// - it is the principal `dev`, each space with the role `dev` in the spaces' order, and `every_space` `dev`.
#[test]
fn the_development_identity_is_written_where_a_role_goes() {
    let answer = Whoami::EverySpace {
        principal: "dev".to_owned(),
        role: WhoamiRole::Dev,
        deployed: BTreeSet::from([space("team-b").unwrap(), space("team-a").unwrap()]),
    };

    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        json!({
            "principal": "dev",
            "spaces": [{"space": "team-a", "role": "dev"}, {"space": "team-b", "role": "dev"}],
            "every_space": "dev",
        })
    );
}

/// A credential for every space is written with its one role in every place where a role goes.
///
/// Scenario: the answer for a listed credential that gives `viewer` in every space, with one space in which something was deployed, is written as JSON.
///
/// Expected behavior:
/// - the space with the role `viewer`, and `every_space` `viewer`.
#[test]
fn a_credential_for_every_space_writes_its_one_role() {
    let answer = Whoami::EverySpace {
        principal: "listed:watch".to_owned(),
        role: Role::Viewer.into(),
        deployed: BTreeSet::from([space("team-a").unwrap()]),
    };

    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        json!({"principal": "listed:watch", "spaces": [{"space": "team-a", "role": "viewer"}], "every_space": "viewer"})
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
    let answer = Whoami::Spaces {
        principal: "listed:ci".to_owned(),
        roles: BTreeMap::from([(space("team-a").unwrap(), Role::Operator)]),
    };

    assert_eq!(
        serde_json::to_value(answer).unwrap(),
        json!({"principal": "listed:ci", "spaces": [{"space": "team-a", "role": "operator"}]})
    );
}
