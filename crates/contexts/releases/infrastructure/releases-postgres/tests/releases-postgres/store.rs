// SPDX-License-Identifier: Apache-2.0
//! What the tests share beside `place`, which gives each test a schema of its own: the adapter over that schema with releases' tables made in it, by both of its moves, the space `shop`, and what one in which nothing was kept has live.

use std::sync::Arc;

use access::Space;
use kept_deployments::LiveKept;
use kinegraph_releases_postgres::{Tables, keep_deployments, make_tables};
use postgres::{Pool, Schema};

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

/// What a space in which nothing was kept has live.
pub(crate) const NOTHING: LiveKept = LiveKept {
    last: None,
    revisions: Vec::new(),
};

/// Returns the space `shop`.
pub(crate) fn shop() -> Space {
    "shop".parse().unwrap()
}
