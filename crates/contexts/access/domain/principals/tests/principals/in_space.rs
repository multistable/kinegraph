// SPDX-License-Identifier: Apache-2.0
//! A principal judged in a space, and outside every space (principals §4, steps 2 and 3).

use access::{Permission, Role, Space};
use kinegraph_principals::{Denied, Principal, Spaces};

/// Returns a space by its name, or none where the name is no space's.
fn space(name: &str) -> Option<Space> {
    name.parse().ok()
}

/// A credential for one space is in that space alone: in another, it is answered as though nothing were there, whatever it asks.
///
/// Scenario: an admin's credential for `north` asks to deploy in `north`, and in `south`, and asks to work in each, which an admin may not.
///
/// Expected behavior:
/// - it deploys in `north`, and is forbidden work there, with its role;
/// - in `south` it is `not_found` for both: a stranger learns nothing of what it may not do there.
#[test]
fn a_credential_for_one_space_is_in_that_space_alone() {
    let admin = Principal::listed("ci", Role::Admin, Spaces::One(space("north").unwrap()));

    assert_eq!(
        admin.in_space(&space("north").unwrap(), Permission::Deploy),
        Ok(())
    );
    assert_eq!(
        admin.in_space(&space("north").unwrap(), Permission::Work),
        Err(Denied::Forbidden {
            permission: Permission::Work,
            role: Some(Role::Admin)
        })
    );
    assert_eq!(
        admin.in_space(&space("south").unwrap(), Permission::Deploy),
        Err(Denied::NotFound)
    );
    assert_eq!(
        admin.in_space(&space("south").unwrap(), Permission::Work),
        Err(Denied::NotFound)
    );
}

/// A credential for every space has its role in each, and the development identity every permission in each.
///
/// Scenario: a viewer's credential for every space and the development identity each ask every permission in two spaces.
///
/// Expected behavior:
/// - the viewer reads and plans in both, and is forbidden each of the other nine, with its role;
/// - the development identity may do all eleven in both.
#[test]
fn a_credential_for_every_space_has_its_role_in_each() {
    let viewer = Principal::listed("watch", Role::Viewer, Spaces::Every);
    let dev = Principal::development();

    for name in ["north", "south"] {
        for permission in Permission::ALL {
            let expected = if [Permission::Read, Permission::Plan].contains(&permission) {
                Ok(())
            } else {
                Err(Denied::Forbidden {
                    permission,
                    role: Some(Role::Viewer),
                })
            };
            assert_eq!(viewer.in_space(&space(name).unwrap(), permission), expected);
            assert_eq!(dev.in_space(&space(name).unwrap(), permission), Ok(()));
        }
    }
}

/// A call that names no space is made by a credential for every space whose role holds its permission, and by the development identity; a credential for one space is forbidden it with no role, as it has none there.
///
/// Scenario: a worker's and an admin's credential for every space, an admin's for one space, and the development identity each ask for a call outside every space that needs `read`.
///
/// Expected behavior:
/// - the admin for every space and the development identity may;
/// - the worker for every space is forbidden it with its role;
/// - the admin for one space is forbidden it with no role.
#[test]
fn a_call_outside_every_space_is_for_a_credential_for_every_space() {
    let forbidden = |role| {
        Err(Denied::Forbidden {
            permission: Permission::Read,
            role,
        })
    };

    assert_eq!(
        Principal::listed("all", Role::Admin, Spaces::Every).outside(Permission::Read),
        Ok(())
    );
    assert_eq!(Principal::development().outside(Permission::Read), Ok(()));
    assert_eq!(
        Principal::listed("w", Role::Worker, Spaces::Every).outside(Permission::Read),
        forbidden(Some(Role::Worker))
    );
    assert_eq!(
        Principal::listed("one", Role::Admin, Spaces::One(space("north").unwrap()))
            .outside(Permission::Read),
        forbidden(None)
    );
}

/// A principal's name says where it comes from.
///
/// Scenario: the development identity and a listed credential named `ci` are named.
///
/// Expected behavior:
/// - `dev`, and `listed:ci`.
#[test]
fn a_principals_name_says_where_it_comes_from() {
    assert_eq!(Principal::development().name(), "dev");
    assert_eq!(
        Principal::listed("ci", Role::Worker, Spaces::Every).name(),
        "listed:ci"
    );
}
