// SPDX-License-Identifier: Apache-2.0
//! The map of checked graphs: a revision's graph is checked from its kept texts once, and read from the map after, in any space whose revision has its digest, as many as the map was made to keep, the least recently read dropped; a graph that is not checked is not kept.

use std::num::NonZeroUsize;

use access::Space;
use kinegraph_runs::StartVerdict;
use kinegraph_starting::{CHECKED_GRAPHS, CheckedGraphs, NotStarted};
use serde_json::json;

use crate::kept_texts::{document, kept};
use crate::planted::DeploymentsFault;
use crate::{Server, shop};

/// Returns how many times the server asked what keeps the deployments for a revision's texts.
fn texts_read(server: &Server) -> u32 {
    server
        .deployments
        .calls
        .counted()
        .get("revisions")
        .copied()
        .unwrap_or_default()
}

/// A revision's graph is checked from its kept texts at its first start, and read from the map at each start after, in its space and in another whose revision has its digest.
///
/// Scenario: `orders` is live in `shop` and, by the same texts, in `depot`; it is started twice in `shop` and once in `depot`.
///
/// Expected behavior:
/// - each is `started`;
/// - the live revision is read at each start, and the revision's texts at the first alone.
#[test]
fn a_revision_s_graph_is_checked_once_and_read_from_the_map_after() {
    let (server, orders) = Server::shop();
    let depot: Space = "depot".parse().unwrap();
    server.deployments.deploy(&depot, &[orders]);
    let body = json!({"workflow": "orders"});
    let verdicts = [
        server.start(&shop(), body.clone()),
        server.start(&shop(), body.clone()),
        server.start(&depot, body),
    ]
    .map(|start| start.unwrap().verdict);

    assert_eq!(verdicts, [StartVerdict::Started; 3]);
    assert_eq!(server.deployments.calls.counted()["live_of"], 3);
    assert_eq!(texts_read(&server), 1);
}

/// The map keeps as many graphs as it was made to, and drops the one read least recently to keep another; by default it keeps [`CHECKED_GRAPHS`], 256.
///
/// Scenario: in `shop`, `orders`, `refunds` and `cherries` are live, and are started in turn, `orders`, `refunds`, `orders`, `cherries`, `orders`, over a map that keeps one graph and over one that keeps two.
///
/// Expected behavior:
/// - over the map of one, the texts are read at each of the five starts;
/// - over the map of two, at the first start of each workflow alone, since `cherries`' graph takes the place of `refunds`', read less recently than `orders`';
/// - the default count is 256.
#[test]
fn the_map_keeps_as_many_graphs_as_it_was_made_to() {
    for (count, read) in [(1, 5), (2, 3)] {
        let server = Server {
            graphs: CheckedGraphs::new(NonZeroUsize::new(count).unwrap()),
            ..Server::default()
        };
        let revisions = ["cherries", "orders", "refunds"]
            .map(|name| kept(name, &document(name, &json!(1)).to_string(), &[]));
        server.deployments.deploy(&shop(), &revisions);
        for workflow in ["orders", "refunds", "orders", "cherries", "orders"] {
            server
                .start(&shop(), json!({"workflow": workflow}))
                .unwrap();
        }

        assert_eq!(texts_read(&server), read, "{count}");
    }
    assert_eq!(CHECKED_GRAPHS.get(), 256);
}

/// A graph that is not checked, since what keeps the deployments did not give its texts, is not kept, and the next start reads them again.
///
/// Scenario: in `shop`, `orders` is started over what keeps the deployments unavailable when a revision's texts are asked for; then, the fault gone, twice more.
///
/// Expected behavior:
/// - the first is `Unavailable`, and the next two are `started`;
/// - the texts are read at the first two starts alone.
#[test]
fn a_graph_that_is_not_checked_is_not_kept() {
    let (server, _) = Server::shop();
    let body = json!({"workflow": "orders"});
    server
        .deployments
        .plant(DeploymentsFault::RevisionsUnavailable);
    let first = server.start(&shop(), body.clone());
    server.deployments.heal();
    let then = [
        server.start(&shop(), body.clone()),
        server.start(&shop(), body),
    ];

    assert_eq!(first, Err(NotStarted::Unavailable));
    assert_eq!(
        then.map(|start| start.unwrap().verdict),
        [StartVerdict::Started; 2]
    );
    assert_eq!(texts_read(&server), 2);
}
