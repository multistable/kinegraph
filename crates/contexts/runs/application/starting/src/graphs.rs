// SPDX-License-Identifier: Apache-2.0
//! [`CheckedGraphs`]: the graphs of revisions that were checked, each held by its space and its digest, as many as it was made to hold, the least recently read dropped; [`CheckedGraphs::graph`] says what a read checks.

use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use access::Space;
use check::Graph;
use deploying::{NotChecked, checked_graph};
use graphs::{Digest, WorkflowName};
use kept_deployments::KeptDeployments;
use lru::LruCache;

/// How many checked graphs [`CheckedGraphs::default`] holds. A graph that it does not hold is checked again when it is next read: one read of its kept texts from what keeps the deployments, and the check, whose cost grows faster than the document's nodes do.
pub const CHECKED_GRAPHS: NonZeroUsize = NonZeroUsize::MIN.saturating_add(255);

/// The map of checked graphs: the graph of each revision read, by its space and its digest, as many as it was made to hold, the least recently read dropped. A digest names its texts for good, so a graph that it holds is never stale; it is held by its space too, so that what one space checked answers no read of another's. What a read checks is [`CheckedGraphs::graph`]'s to say.
#[derive(Debug)]
pub struct CheckedGraphs {
    /// The graphs, by space and digest, in the order in which they were last read.
    held: Mutex<LruCache<(Space, Digest), Arc<Graph>>>,
}

impl CheckedGraphs {
    /// Returns an empty map that holds as many as `count` graphs.
    #[must_use]
    pub fn new(count: NonZeroUsize) -> Self {
        Self {
            held: Mutex::new(LruCache::new(count)),
        }
    }

    /// Returns the graph of the revision of `workflow` that `kept` keeps in `space` under `digest`: the one that this map holds under the space and the digest, which is not checked again; or, where it holds none, the one that releases' [`checked_graph`] checks, which it then holds. Two reads that miss one space and digest at once each check it, and the map holds the graph put last, which is the same graph.
    ///
    /// # Errors
    ///
    /// [`NotChecked`] as [`checked_graph`] answers it, where the map holds no graph under the space and the digest; nothing is held of it, so the next read checks again.
    pub async fn graph(
        &self,
        kept: &impl KeptDeployments,
        space: &Space,
        workflow: &WorkflowName,
        digest: &Digest,
    ) -> Result<Arc<Graph>, NotChecked> {
        let key = (space.clone(), digest.clone());
        if let Some(graph) = self.held().get(&key) {
            return Ok(Arc::clone(graph));
        }
        let graph = Arc::new(checked_graph(kept, space, workflow, digest).await?);
        self.held().put(key, Arc::clone(&graph));
        Ok(graph)
    }

    /// Returns the graph that the map holds under `space` and `digest`, which is then the most recently read; none where it holds none. Nothing is read or checked: a caller that may read no store, such as a run's program under the Temporal runner, reads the map so.
    #[must_use]
    pub fn held_graph(&self, space: &Space, digest: &Digest) -> Option<Arc<Graph>> {
        let key = (space.clone(), digest.clone());
        self.held().get(&key).map(Arc::clone)
    }

    /// Returns what the map holds. A caller that panicked while it held it left nothing half written, since each change is one call of the map, so what it left is read as it stands.
    fn held(&self) -> MutexGuard<'_, LruCache<(Space, Digest), Arc<Graph>>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for CheckedGraphs {
    /// Returns an empty map that holds as many as [`CHECKED_GRAPHS`].
    fn default() -> Self {
        Self::new(CHECKED_GRAPHS)
    }
}
