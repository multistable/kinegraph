// SPDX-License-Identifier: Apache-2.0
//! `whoami` answers a principal with its name and its role in each space that its credential is for.

use std::collections::BTreeSet;
use std::future::{Future, ready};
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};

use access::{Role, RoleInSpace, Space, Whoami, WhoamiRole};
use deployed_spaces::{DeployedSpaces, Unavailable};
use kinegraph_whoami::whoami;
use principals::{Principal, Scope};

/// An adapter that answers with what it was given, and counts how often it is asked.
struct Answering {
    /// What it answers.
    answer: Result<BTreeSet<Space>, Unavailable>,
    /// How often it was asked.
    asked: AtomicUsize,
}

impl Answering {
    /// Returns an adapter that answers `answer`.
    const fn new(answer: Result<BTreeSet<Space>, Unavailable>) -> Self {
        Self {
            answer,
            asked: AtomicUsize::new(0),
        }
    }
}

impl DeployedSpaces for Answering {
    fn spaces(&self) -> impl Future<Output = Result<BTreeSet<Space>, Unavailable>> + Send {
        self.asked.fetch_add(1, Ordering::Relaxed);
        ready(self.answer.clone())
    }
}

/// Returns the output of a future that is ready when it is first asked, or none where it is not.
fn at_once<F: Future>(future: F) -> Option<F::Output> {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => Some(output),
        Poll::Pending => None,
    }
}

/// Returns a space by its name, or none where the name is no space's.
fn space(name: &str) -> Option<Space> {
    name.parse().ok()
}

/// A credential for one space is answered with that space and its role, and the port is not asked.
///
/// Scenario: `whoami` is asked for an operator's credential for `north`, with a port that knows deployments in `south`.
///
/// Expected behavior:
/// - its name, `north` as operator, and no `every_space`;
/// - the port was not asked.
#[test]
fn a_credential_for_one_space_is_answered_with_it() {
    let deployed = Answering::new(Ok(BTreeSet::from([space("south").unwrap()])));
    let principal = Principal::listed("ci", Role::Operator, Scope::One(space("north").unwrap()));

    assert_eq!(
        at_once(whoami(&principal, &deployed)).unwrap(),
        Ok(Whoami {
            principal: "listed:ci".to_owned(),
            spaces: vec![RoleInSpace {
                space: space("north").unwrap(),
                role: WhoamiRole::Operator
            }],
            every_space: None,
        })
    );
    assert_eq!(deployed.asked.load(Ordering::Relaxed), 0);
}

/// A credential for every space is answered with its role, in every space and in each space in which something was deployed; the development identity is answered so, with `dev` for its role.
///
/// Scenario: `whoami` is asked for a viewer's credential for every space and for the development identity, with a port that knows deployments in `north` and `south`.
///
/// Expected behavior:
/// - the viewer: `every_space` viewer, and the two spaces as viewer;
/// - the development identity: `dev`, `every_space` dev, and the two spaces as dev.
#[test]
fn a_credential_for_every_space_is_answered_with_what_was_deployed() {
    let deployed = Answering::new(Ok(BTreeSet::from([
        space("south").unwrap(),
        space("north").unwrap(),
    ])));
    let answered = |principal: &Principal, role| Whoami {
        principal: principal.name().to_owned(),
        spaces: vec![
            RoleInSpace {
                space: space("north").unwrap(),
                role,
            },
            RoleInSpace {
                space: space("south").unwrap(),
                role,
            },
        ],
        every_space: Some(role),
    };
    let viewer = Principal::listed("watch", Role::Viewer, Scope::Every);
    let dev = Principal::development();

    assert_eq!(
        at_once(whoami(&viewer, &deployed)).unwrap(),
        Ok(answered(&viewer, WhoamiRole::Viewer))
    );
    assert_eq!(
        at_once(whoami(&dev, &deployed)).unwrap(),
        Ok(answered(&dev, WhoamiRole::Dev))
    );
    assert_eq!(dev.name(), "dev");
}

/// A credential for every space is not answered where the port does not answer.
///
/// Scenario: `whoami` is asked for an admin's credential for every space, with a port that answers that it is unavailable.
///
/// Expected behavior:
/// - `Unavailable`.
#[test]
fn a_port_that_does_not_answer_leaves_whoami_unanswered() {
    let deployed = Answering::new(Err(Unavailable));
    let admin = Principal::listed("root", Role::Admin, Scope::Every);

    assert_eq!(
        at_once(whoami(&admin, &deployed)).unwrap(),
        Err(Unavailable)
    );
}
