// SPDX-License-Identifier: Apache-2.0
//! The map of checked graphs: a space's revision is checked from its kept texts at its first start there, and read from the map after, as many as the map was made to hold, the least recently read dropped; a graph that is not checked is not held.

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
    server.deployments.calls.of("revisions")
}

/// A space's revision is checked from its kept texts at its first start there, and read from the map at each start after; a space that keeps the same texts checks them for itself, since what one space checked answers no start of another's.
///
/// Scenario: `orders` is live in `shop` and, by the same texts, in `depot`; it is started twice in `shop`, then twice in `depot`.
///
/// Expected behavior:
/// - each is `started`;
/// - the live revision is read at each start, and the revision's texts at the first start in each space alone.
#[test]
fn a_space_s_revision_is_checked_at_its_first_start_there_and_read_from_the_map_after() {
    let (server, orders) = Server::shop();
    let depot: Space = "depot".parse().unwrap();
    server.deployments.deploy(&depot, &[orders]);
    let body = json!({"workflow": "orders"});
    let mut texts = Vec::new();
    for space in [shop(), shop(), depot.clone(), depot] {
        let verdict = server.start(&space, body.clone()).unwrap().verdict;
        assert_eq!(verdict, StartVerdict::Started, "{space:?}");
        texts.push(texts_read(&server));
    }

    assert_eq!(server.deployments.calls.of("live_of"), 4);
    assert_eq!(texts, [1, 1, 2, 2]);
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

/// The map gives a graph that it holds by its space and its digest, and reads nothing to give it; a space or a digest that it holds no graph under gives none.
///
/// Scenario: `orders` is live in `shop` and in `depot`, and is started in `shop`; the map is asked for the graph of `orders`' digest in `shop` and in `depot`, and of another digest in `shop`.
///
/// Expected behavior:
/// - a graph is given in `shop`, which the start checked;
/// - none in `depot`, and none of the other digest;
/// - the texts are read once, at the start.
#[test]
fn the_map_gives_a_graph_that_it_holds_by_its_space_and_digest_and_reads_nothing() {
    let (server, orders) = Server::shop();
    let depot: Space = "depot".parse().unwrap();
    server
        .deployments
        .deploy(&depot, std::slice::from_ref(&orders));
    server.started();
    let other: kinegraph_graphs::Digest =
        serde_json::from_value(json!(format!("sha256:{}", "0".repeat(64)))).unwrap();

    let held = server.graphs.held_graph(&shop(), &orders.digest);
    assert!(held.is_some());
    assert!(server.graphs.held_graph(&depot, &orders.digest).is_none());
    assert!(server.graphs.held_graph(&shop(), &other).is_none());
    assert_eq!(texts_read(&server), 1);
}

/// A graph that the map gives is then its most recently read, so it is kept in the place of one read less recently.
///
/// Scenario: in `shop`, `orders`, `refunds` and `cherries` are live, over a map that keeps two graphs; `orders` and then `refunds` are started; the map is asked for `orders`' graph; then `cherries`, `orders` and `refunds` are started.
///
/// Expected behavior:
/// - the map gives `orders`' graph;
/// - the texts are read at the starts of `orders`, `refunds`, `cherries` and then `refunds` again, and not at `orders`' second start: `cherries`' graph took the place of `refunds`', read less recently once the map gave `orders`'.
#[test]
fn a_graph_that_the_map_gives_is_then_its_most_recently_read() {
    let server = Server {
        graphs: CheckedGraphs::new(NonZeroUsize::new(2).unwrap()),
        ..Server::default()
    };
    let revisions = ["cherries", "orders", "refunds"]
        .map(|name| kept(name, &document(name, &json!(1)).to_string(), &[]));
    server.deployments.deploy(&shop(), &revisions);
    let start = |workflow: &str| {
        server
            .start(&shop(), json!({"workflow": workflow}))
            .unwrap();
        texts_read(&server)
    };
    let before = [start("orders"), start("refunds")];
    let held = server.graphs.held_graph(&shop(), &revisions[1].digest);
    let after = [start("cherries"), start("orders"), start("refunds")];

    assert!(held.is_some());
    assert_eq!((before, after), ([1, 2], [3, 3, 4]));
}
