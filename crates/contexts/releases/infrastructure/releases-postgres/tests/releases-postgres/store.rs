// SPDX-License-Identifier: Apache-2.0
//! What the tests share beside `place`, which gives each test a schema of its own: the adapter over that schema with releases' tables made in it, by both of its moves, and the space `shop`.

use std::sync::Arc;

use access::Space;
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

/// Returns the space `shop`.
pub(crate) fn shop() -> Space {
    "shop".parse().unwrap()
}
