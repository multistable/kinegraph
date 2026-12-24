// SPDX-License-Identifier: Apache-2.0
//! `whoami` answers a principal with its name and its role in each space that its credential is for.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

use access::{Role, Whoami};
use at_once::at_once;
use deployed_spaces::NotRead;
use kinegraph_whoami::whoami;
use principals::{Principal, Spaces};

use crate::answering::Answering;
use crate::by_name::{space, spaces};

/// A credential for one space is answered with that space and its role, and the port is not asked.
///
/// Scenario: `whoami` is asked for an operator's credential for `north`, with a port that knows deployments in `south`.
///
/// Expected behavior:
/// - its name, `north` as operator, and no `every_space`;
/// - the port was not asked.
#[test]
fn a_credential_for_one_space_is_answered_with_it() {
    let deployed = Answering::new(Ok(spaces(&["south"]).unwrap()));
    let principal = Principal::listed("ci", Role::Operator, Spaces::One(space("north").unwrap()));

    assert_eq!(
        at_once(whoami(&principal, &deployed)).unwrap(),
        Ok(Whoami::Spaces {
            principal: "listed:ci".to_owned(),
            roles: BTreeMap::from([(space("north").unwrap(), Role::Operator)]),
        })
    );
    assert_eq!(deployed.asked.load(Ordering::Relaxed), 0);
}

/// A credential for every space is answered with its role, in every space and in each space in which something was deployed; the development identity is answered so, by its own case, which writes `dev` for its role.
///
/// Scenario: `whoami` is asked for a viewer's credential for every space and for the development identity, with a port that knows deployments in `north` and `south`.
///
/// Expected behavior:
/// - the viewer: `every_space` viewer, and the two spaces as viewer;
/// - the development identity: its own case, with the two spaces;
/// - the port was asked once for each.
#[test]
fn a_credential_for_every_space_is_answered_with_what_was_deployed() {
    let deployed = Answering::new(Ok(spaces(&["south", "north"]).unwrap()));
    let both = spaces(&["north", "south"]).unwrap();
    let viewer = Principal::listed("watch", Role::Viewer, Spaces::Every);
    let dev = Principal::development();

    assert_eq!(
        at_once(whoami(&viewer, &deployed)).unwrap(),
        Ok(Whoami::EverySpace {
            principal: "listed:watch".to_owned(),
            role: Role::Viewer,
            deployed: both.clone(),
        })
    );
    assert_eq!(
        at_once(whoami(&dev, &deployed)).unwrap(),
        Ok(Whoami::Development { deployed: both })
    );
    assert_eq!(dev.name(), "dev");
    assert_eq!(deployed.asked.load(Ordering::Relaxed), 2);
}

/// A credential for every space and the development identity are not answered where the port does not say the spaces, and why is the port's.
///
/// Scenario: `whoami` is asked for an admin's credential for every space and for the development identity, each with a port that answers that it is unavailable, and with one that answers that what it holds is unreadable.
///
/// Expected behavior:
/// - the admin's credential and the development identity are each answered with what its port answered: `Unavailable`, then `Unreadable`.
#[test]
fn a_port_that_does_not_say_the_spaces_leaves_whoami_unanswered() {
    let asking = [
        Principal::listed("root", Role::Admin, Spaces::Every),
        Principal::development(),
    ];

    for not_read in [NotRead::Unavailable, NotRead::Unreadable] {
        for principal in &asking {
            let deployed = Answering::new(Err(not_read));

            assert_eq!(
                at_once(whoami(principal, &deployed)).unwrap(),
                Err(not_read),
                "{}",
                principal.name()
            );
        }
    }
}
