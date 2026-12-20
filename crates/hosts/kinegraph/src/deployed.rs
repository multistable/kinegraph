// SPDX-License-Identifier: Apache-2.0
//! The spaces in which something was deployed, for access's port: none, as the server cannot yet deploy.

use std::collections::BTreeSet;
use std::future::{Future, ready};

use access::Space;
use deployed_spaces::{DeployedSpaces, Unavailable};

/// The adapter of a server that cannot deploy: nothing was deployed in any space.
pub(crate) struct NothingDeployed;

impl DeployedSpaces for NothingDeployed {
    fn spaces(&self) -> impl Future<Output = Result<BTreeSet<Space>, Unavailable>> + Send {
        ready(Ok(BTreeSet::new()))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use deployed_spaces::suite;

    use super::NothingDeployed;

    /// The adapter passes the port's suite: where nothing was deployed, it names no space.
    ///
    /// Scenario: the port's suite is run over the adapter, with no deployment.
    ///
    /// Expected behavior:
    /// - it passes, at once.
    #[test]
    fn nothing_deployed_passes_the_ports_suite() {
        let run = pin!(suite(&NothingDeployed, &BTreeSet::new()))
            .poll(&mut Context::from_waker(Waker::noop()));

        assert_eq!(run, Poll::Ready(Ok(())));
    }
}
