// SPDX-License-Identifier: Apache-2.0
//! What the tests share beside `place`, which gives each test a schema of its own: the adapter over that schema with releases' tables made in it, by both of its moves, and a revision and a deployment to keep.

use std::num::NonZeroU32;
use std::sync::Arc;

use access::Space;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use kept_deployments::Deployment;
use kinegraph_releases_postgres::{Tables, keep_deployments, make_tables};
use postgres::{Pool, Schema};
use releases::{Change, Labels};

use crate::place::{Place, moving};

/// Returns releases' two moves for a store in `schema`, in their order.
pub(crate) fn moves(schema: &Schema) -> [String; 2] {
    [make_tables(schema), keep_deployments(schema)]
}

/// Makes releases' tables in the schema of `place`, by both of their moves, and returns a pool of its connections and the adapter over it.
pub(crate) async fn store(place: &Place) -> (Arc<Pool>, Tables) {
    let pool = Arc::new(Pool::new(place).unwrap());
    let moves = moves(&place.schema);
    moving(&pool, &place.schema, &moves.each_ref().map(String::as_str))
        .await
        .unwrap();
    (Arc::clone(&pool), Tables::new(pool))
}

/// Returns the space `shop`.
pub(crate) fn shop() -> Space {
    "shop".parse().unwrap()
}

/// Returns a revision of `workflow`, under a digest of `byte`, with `document` and `manifests` as its texts: the adapter judges none of them.
pub(crate) fn revision(workflow: &str, byte: u8, document: &str, manifests: &[&str]) -> Kept {
    Kept {
        workflow: WorkflowName::written(workflow).unwrap(),
        digest: Digest::from_sha256([byte; 32]),
        document: document.to_owned(),
        manifests: manifests.iter().map(|&text| text.to_owned()).collect(),
    }
}

/// Returns a deployment over the deployment numbered `after`, or over none where it is 0, that made `live` live, each as its workflow added: made by `dev`, not pruning, with no label and no evidence.
pub(crate) fn over(after: u32, live: &[&Kept]) -> Deployment {
    Deployment {
        after: NonZeroU32::new(after),
        made_by: "dev".to_owned(),
        made_at: "2026-12-27T09:30:00Z".parse().unwrap(),
        prune: false,
        labels: Labels::default(),
        evidence: None,
        live: live.iter().map(|&kept| kept.clone()).collect(),
        changes: (live.iter())
            .map(|kept| Change::Added {
                workflow: kept.workflow.clone(),
                revision: kept.digest.clone(),
            })
            .collect(),
    }
}
