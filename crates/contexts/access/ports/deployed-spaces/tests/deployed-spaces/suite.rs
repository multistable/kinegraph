// SPDX-License-Identifier: Apache-2.0
//! The suite catches an adapter that names other spaces than those in which something was deployed, or that does not answer.

use std::collections::BTreeSet;
use std::future::{Future, ready};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use access::Space;
use kinegraph_deployed_spaces::{Broken, DeployedSpaces, Unavailable, suite};

/// An adapter that answers with what it was given.
struct Answering(Result<BTreeSet<Space>, Unavailable>);

impl DeployedSpaces for Answering {
    fn spaces(&self) -> impl Future<Output = Result<BTreeSet<Space>, Unavailable>> + Send {
        ready(self.0.clone())
    }
}

/// Returns the output of a future that is ready when it is first asked, or none where it is not.
fn at_once<F: Future>(future: F) -> Option<F::Output> {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => Some(output),
        Poll::Pending => None,
    }
}

/// Returns the spaces of the names, or none where a name is no space's.
fn spaces(names: &[&str]) -> Option<BTreeSet<Space>> {
    names.iter().map(|name| name.parse().ok()).collect()
}

/// An adapter that names the spaces in which something was deployed, and no other, passes; so does one that names none where nothing was.
///
/// Scenario: the suite is run over an adapter that names `a` and `b` after deployments in `a` and `b`, and over one that names none after none.
///
/// Expected behavior:
/// - both pass.
#[test]
fn an_adapter_that_names_what_was_deployed_passes() {
    let deployed = spaces(&["a", "b"]).unwrap();

    assert_eq!(
        at_once(suite(&Answering(Ok(deployed.clone())), &deployed)),
        Some(Ok(()))
    );
    assert_eq!(
        at_once(suite(&Answering(Ok(BTreeSet::new())), &BTreeSet::new())),
        Some(Ok(()))
    );
}

/// An adapter that names a space more or a space fewer, or that does not answer, is caught.
///
/// Scenario: after deployments in `a` and `b`, the suite is run over an adapter that names `a`, `b` and `c`, one that names `a` alone, and one that answers that it is unavailable.
///
/// Expected behavior:
/// - the first two break `Named`, with what they named and what was deployed;
/// - the third breaks `Unavailable`.
#[test]
fn an_adapter_that_names_other_spaces_or_does_not_answer_is_caught() {
    let deployed = spaces(&["a", "b"]).unwrap();

    for named in [spaces(&["a", "b", "c"]).unwrap(), spaces(&["a"]).unwrap()] {
        assert_eq!(
            at_once(suite(&Answering(Ok(named.clone())), &deployed)),
            Some(Err(Broken::Named {
                named,
                deployed: deployed.clone()
            }))
        );
    }
    assert_eq!(
        at_once(suite(&Answering(Err(Unavailable)), &deployed)),
        Some(Err(Broken::Unavailable))
    );
}
