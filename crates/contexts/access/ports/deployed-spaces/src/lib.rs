// SPDX-License-Identifier: Apache-2.0
//! The spaces in which something was deployed: what access asks of whoever knows them, to answer `whoami` for a credential for every space (principals §3, API §7.4).
//!
//! access keeps no list of spaces (principals §1), and what was deployed is releases' to know, above it on the map. So access asks through this port, and a host hands it the adapter. Each adapter passes [`suite`]: it names each space in which something was deployed, and no other. An adapter whose source can fail to answer, or can hold what cannot be read, holds its [`NotRead`] in its own tests, since only it can make its source stop or spoil what it holds. `kinegraph-at-once` runs the suite, or a caller of the port, over an adapter that answers at once, with no runtime.

use std::collections::BTreeSet;
use std::future::Future;

use access::Space;

/// What says in which spaces something was deployed.
pub trait DeployedSpaces {
    /// Returns each space in which something was deployed, or why they are not known: [`NotRead::Unavailable`] where what keeps the deployments did not serve the call, and [`NotRead::Unreadable`] where it answered and what it holds of the spaces cannot be read back as it was kept.
    ///
    /// [`NotRead`] is for an adapter whose source can fail to answer, or can hold what cannot be read. Such an adapter's own tests hold it, since only it can make its source stop or spoil what it holds; [`suite`] does not.
    fn spaces(&self) -> impl Future<Output = Result<BTreeSet<Space>, NotRead>> + Send;
}

/// Why the spaces are not known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// What keeps the deployments did not serve the call, for any cause but the one that [`NotRead::Unreadable`] names: it did not answer, it answered that it cannot for now, or it failed the call. Nothing is known of what it holds, and asking again may be answered.
    Unavailable,
    /// What keeps the deployments answered, and what it holds of the spaces cannot be read back as it was kept: a kept value, or its own structure, such as a table that is gone or a damaged page. Asking again is answered the same until what it holds is mended.
    Unreadable,
}

/// How an adapter breaks the port's first clause, in the state that its caller arranged: what [`suite`] returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Broken {
    /// It answered that the spaces are not known, though what it reads was arranged to answer.
    NotRead(NotRead),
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
/// The caller deploys something in each space of `deployed` through what the adapter reads, and in no other, and then calls this. An adapter passes where it names those spaces and no other. An adapter that answers [`NotRead`] there breaks the clause too, since what it reads was arranged to answer.
///
/// # Errors
///
/// Returns [`Broken`] where the adapter answers [`NotRead`], or names other spaces.
pub async fn suite(
    adapter: &impl DeployedSpaces,
    deployed: &BTreeSet<Space>,
) -> Result<(), Broken> {
    let named = adapter.spaces().await.map_err(Broken::NotRead)?;
    if named == *deployed {
        Ok(())
    } else {
        Err(Broken::Named {
            named,
            deployed: deployed.clone(),
        })
    }
}
