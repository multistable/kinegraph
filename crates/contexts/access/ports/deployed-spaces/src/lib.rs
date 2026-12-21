// SPDX-License-Identifier: Apache-2.0
//! The spaces in which something was deployed: what access asks of whoever knows them, to answer `whoami` for a credential for every space (principals §3, API §7.4).
//!
//! access keeps no list of spaces (principals §1), and what was deployed is releases' to know, above it on the map. So access asks through this port, and a host hands it the adapter. Each adapter passes [`suite`]: it names each space in which something was deployed, and no other. An adapter whose source can fail to answer holds its [`Unavailable`] in its own tests, since only it can make its source stop. [`at_once`] runs the suite, or a caller of the port, over an adapter that answers at once, with no runtime.

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use access::Space;

/// What says in which spaces something was deployed.
pub trait DeployedSpaces {
    /// Returns each space in which something was deployed, or [`Unavailable`] where what keeps the deployments did not answer.
    ///
    /// [`Unavailable`] is for an adapter whose source can fail to answer. Such an adapter's own tests hold it, since only it can make its source stop; [`suite`] does not.
    fn spaces(&self) -> impl Future<Output = Result<BTreeSet<Space>, Unavailable>> + Send;
}

/// What keeps the deployments did not answer, so the spaces are not known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unavailable;

/// How an adapter breaks the port's first clause, in the state that its caller arranged: what [`suite`] returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Broken {
    /// It answered [`Unavailable`], though what it reads was arranged to answer.
    Unavailable,
    /// It named other spaces than those in which something was deployed.
    Named {
        /// The spaces that it named.
        named: BTreeSet<Space>,
        /// The spaces in which something was deployed.
        deployed: BTreeSet<Space>,
    },
}

/// Holds an adapter to the port's first clause, and returns how it breaks it, if it does: the spaces that it names are those in which something was deployed, in the state that its caller arranged.
///
/// The caller deploys something in each space of `deployed` through what the adapter reads, and in no other, and then calls this. An adapter passes where it names those spaces and no other. An adapter that answers [`Unavailable`] there breaks the clause too, since what it reads was arranged to answer.
///
/// # Errors
///
/// Returns [`Broken`] where the adapter answers [`Unavailable`], or names other spaces.
pub async fn suite(
    adapter: &impl DeployedSpaces,
    deployed: &BTreeSet<Space>,
) -> Result<(), Broken> {
    let named = adapter
        .spaces()
        .await
        .map_err(|Unavailable| Broken::Unavailable)?;
    if named == *deployed {
        Ok(())
    } else {
        Err(Broken::Named {
            named,
            deployed: deployed.clone(),
        })
    }
}

/// Returns the output of `future` where it is ready when it is first asked, or none where it is not.
///
/// A test runs [`suite`], or what calls the port, with it over an adapter that answers at once, with no runtime.
pub fn at_once<F: Future>(future: F) -> Option<F::Output> {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => Some(output),
        Poll::Pending => None,
    }
}
