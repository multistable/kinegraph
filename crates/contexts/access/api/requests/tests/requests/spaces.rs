// SPDX-License-Identifier: Apache-2.0
//! A1: a space is closed. A request in a space in which its principal has no role is answered as though nothing were there, whatever it asks and whatever its body holds (principals §7).

use access::{Permission, Role};
use output::Reason;

use crate::served::{Asked, For, OTHER, OWN, address, bearer, bearers, in_production, problem_of};

/// Every call in a space, asked by a credential of each role for another space, is `not_found`, with the same reply each time, whatever its body.
///
/// Scenario: each planted call, one for each permission, is asked in `south` with the listed credential of each role for `north` and with the signed one, with no body, with a body that is not JSON, and with one past the call's bound, each named as text.
///
/// Expected behavior:
/// - every reply is `not_found`, the same bytes each time as the first;
/// - so none says the permission, the role or anything of the body.
#[test]
fn a_credential_for_another_space_finds_nothing_there() {
    let first = Asked::post(&address(OTHER, Permission::Read))
        .with("authorization", &bearer(Role::Viewer, For::Own));
    let not_found = in_production(&first).unwrap();
    assert_eq!(problem_of(&not_found), Some(Reason::NotFound));

    for permission in Permission::ALL {
        for role in Role::ALL {
            for credential in bearers(role, For::Own) {
                for body in [Vec::new(), b"not json".to_vec(), vec![b' '; 2_000]] {
                    let asked = Asked::post(&address(OTHER, permission))
                        .with("authorization", &credential)
                        .with("content-type", "text/plain")
                        .body(body);

                    assert_eq!(
                        in_production(&asked).unwrap(),
                        not_found,
                        "{role:?} {permission:?} {credential}"
                    );
                }
            }
        }
    }
    assert_ne!(OWN, OTHER);
}

/// A segment of an address that is no space's name is answered as a space with nothing in it, for any principal.
///
/// Scenario: a call is asked in `North`, in `a--b` and in a name of 64 characters, with the admin's credential for every space.
///
/// Expected behavior:
/// - each is `not_found`.
#[test]
fn an_address_that_names_no_space_finds_nothing() {
    for space in ["North".to_owned(), "a--b".to_owned(), "a".repeat(64)] {
        let asked = Asked::post(&address(&space, Permission::Read))
            .with("authorization", &bearer(Role::Admin, For::Every));

        assert_eq!(
            problem_of(&in_production(&asked).unwrap()),
            Some(Reason::NotFound),
            "{space}"
        );
    }
}
