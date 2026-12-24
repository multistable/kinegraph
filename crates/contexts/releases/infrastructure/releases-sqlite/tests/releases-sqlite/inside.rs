// SPDX-License-Identifier: Apache-2.0
//! A keep that another adapter makes from inside a call: once the call's connection has run a given count of SQLite's steps, the other keeps a deployment, and its answer is put where the test reads it.

use std::num::NonZeroU32;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use access::Space;
use at_once::at_once;
use kept_deployments::{Deployment, KeptDeployments, NotKept};
use kinegraph_releases_sqlite::Tables;
use sqlite::Connection;

/// Where the other adapter's answer is put: none until it keeps, and none where it never does.
#[derive(Default)]
pub(crate) struct Inside(Arc<Mutex<Option<Result<NonZeroU32, NotKept>>>>);

impl Inside {
    /// Returns what the other adapter answered as it kept, or none where it never kept.
    pub(crate) fn answered(&self) -> Option<Result<NonZeroU32, NotKept>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// Has `other` keep `deployment` in `space` once `own` has run `at` of SQLite's steps, from inside whichever call `own` then runs; and returns where that keep's answer is put.
pub(crate) fn keep_inside(
    own: &mut Connection,
    at: usize,
    other: Tables,
    space: Space,
    deployment: Deployment,
) -> Inside {
    let inside = Inside::default();
    let told = Arc::clone(&inside.0);
    let steps = AtomicUsize::new(0);
    own.progress_handler(
        1,
        Some(move || {
            if steps.fetch_add(1, Ordering::SeqCst) + 1 == at {
                let kept = at_once(other.keep(&space, &deployment));
                *told.lock().unwrap_or_else(PoisonError::into_inner) = kept;
            }
            false
        }),
    )
    .unwrap();
    inside
}
