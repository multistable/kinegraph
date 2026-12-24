// SPDX-License-Identifier: Apache-2.0
//! [`CheckedGraphs`]: the graph of each revision that a start or a runner reads, checked once and kept by its digest, as many as [`CHECKED_GRAPHS`], the least recently read dropped.

use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use access::Space;
use check::Graph;
use deploying::{NotChecked, checked_graph};
use graphs::{Digest, WorkflowName};
use kept_deployments::KeptDeployments;
use lru::LruCache;

/// How many checked graphs [`CheckedGraphs::default`] keeps. A graph that is not kept is checked again when it is next read: one read of its kept texts from what keeps the deployments, and the check, whose cost grows faster than the document's nodes do.
pub const CHECKED_GRAPHS: NonZeroUsize = NonZeroUsize::MIN.saturating_add(255);

/// The map of checked graphs: the graph of each revision read, by its digest, as many as it was made to keep, the least recently read dropped. A digest names its texts for good, so a graph that it keeps is never stale, and a graph read in one space serves every space whose revision has that digest. One value serves a start and a runner both.
#[derive(Debug)]
pub struct CheckedGraphs {
    /// The graphs, by digest, in the order in which they were last read.
    held: Mutex<LruCache<Digest, Arc<Graph>>>,
}

impl CheckedGraphs {
    /// Returns an empty map that keeps as many as `count` graphs.
    #[must_use]
    pub fn new(count: NonZeroUsize) -> Self {
        Self {
            held: Mutex::new(LruCache::new(count)),
        }
    }

    /// Returns the graph of the revision of `workflow` that `kept` keeps in `space` under `digest`: the one that this map keeps under the digest, or, where it keeps none, the one that releases' [`checked_graph`] checks, which it then keeps.
    ///
    /// # Errors
    ///
    /// [`NotChecked`] as [`checked_graph`] answers it, where the map keeps no graph under the digest; nothing is kept of it, so the next read asks again.
    pub async fn graph(
        &self,
        kept: &impl KeptDeployments,
        space: &Space,
        workflow: &WorkflowName,
        digest: &Digest,
    ) -> Result<Arc<Graph>, NotChecked> {
        if let Some(graph) = self.held().get(digest) {
            return Ok(Arc::clone(graph));
        }
        let graph = Arc::new(checked_graph(kept, space, workflow, digest).await?);
        self.held().put(digest.clone(), Arc::clone(&graph));
        Ok(graph)
    }

    /// Returns what the map keeps. A caller that panicked while it held it left nothing half written, since each change is one call of the map, so what it left is read as it stands.
    fn held(&self) -> MutexGuard<'_, LruCache<Digest, Arc<Graph>>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for CheckedGraphs {
    /// Returns an empty map that keeps as many as [`CHECKED_GRAPHS`].
    fn default() -> Self {
        Self::new(CHECKED_GRAPHS)
    }
}
