// SPDX-License-Identifier: Apache-2.0
//! What `start` answers where what keeps the runs or the deployments does not serve it, holds what cannot be read back, or keeps a live revision that this build's check refuses: never a run that is not kept, and never the runner asked.

use kinegraph_starting::NotStarted;
use log::Level;
use serde_json::json;

use crate::kept_texts::{checked, kept};
use crate::planted::{DeploymentsFault, RunsFault};
use crate::said::{listen, said_with};
use crate::{Server, shop};

/// What keeps the runs answers a start as its fault says: one that did not serve the call is `Unavailable`, and one whose holding cannot be read back, or that answers what it never answers a start, is `Unreadable`.
///
/// Scenario: in `shop`, where `orders` is live, `orders` is started with a key over what keeps the runs planted, in turn, with each fault: unavailable and unreadable at every call, at the look by the key; unavailable and unreadable at the keep alone; and a keep answered as of a run that is not kept.
///
/// Expected behavior:
/// - each is answered as the list in the test says;
/// - the runner is asked to carry out no run.
#[test]
fn a_fault_of_what_keeps_the_runs_answers_the_start_as_unavailable_or_unreadable() {
    let faults = [
        (RunsFault::Unavailable, NotStarted::Unavailable),
        (RunsFault::Unreadable, NotStarted::Unreadable),
        (RunsFault::StartUnavailable, NotStarted::Unavailable),
        (RunsFault::StartUnreadable, NotStarted::Unreadable),
        (RunsFault::StartNoRun, NotStarted::Unreadable),
    ];
    for (fault, answered) in faults {
        let (server, _) = Server::shop();
        server.runs.plant(fault);
        let start = server.start(&shop(), json!({"workflow": "orders", "key": "order-7"}));

        assert_eq!(start, Err(answered), "{fault:?}");
        assert_eq!(server.runner.carried(), [], "{fault:?}");
    }
}

/// What keeps the deployments answers a start as its fault says, at the live revision or at its texts: one that did not serve the call is `Unavailable`, and one whose holding cannot be read back, whose live revision is kept under no digest, or whose texts are not the revision kept, is `Unreadable`.
///
/// Scenario: in `shop`, where `orders` is live, `orders` is started over what keeps the deployments planted, in turn, with each fault: unavailable and unreadable at every call; unavailable when the revision's texts are asked for; a live revision answered by a digest under which none is kept; and a document given back as a text that is no JSON.
///
/// Expected behavior:
/// - each is answered as the list in the test says;
/// - nothing is handed to what keeps the runs, nor to the runner.
#[test]
fn a_fault_of_what_keeps_the_deployments_answers_the_start_as_unavailable_or_unreadable() {
    let faults = [
        (DeploymentsFault::Unavailable, NotStarted::Unavailable),
        (DeploymentsFault::Unreadable, NotStarted::Unreadable),
        (
            DeploymentsFault::RevisionsUnavailable,
            NotStarted::Unavailable,
        ),
        (DeploymentsFault::LiveUnkept, NotStarted::Unreadable),
        (DeploymentsFault::NotJson, NotStarted::Unreadable),
    ];
    for (fault, answered) in faults {
        let (server, _) = Server::shop();
        server.deployments.plant(fault);
        let start = server.start(&shop(), json!({"workflow": "orders"}));

        assert_eq!(start, Err(answered), "{fault:?}");
        assert_eq!(server.runs.calls.counted().get("start"), None, "{fault:?}");
        assert_eq!(server.runner.carried(), [], "{fault:?}");
    }
}

/// A start of a workflow whose live revision this build's check refuses is `Unavailable`, since a newer build deployed it, and a server of that build takes the start (starts §2); the server says so at the level of a warning, with the revision's digest and each finding's rule, and nothing that the revision states.
///
/// Scenario: in `shop`, `orders` is kept live with a node `pay` of the kind `shop.pay@1` and a node `mail` of `shop.mail@2`, whose manifests are not kept, as a newer build's check could take them, and is started.
///
/// Expected behavior:
/// - it is `Unavailable`, and nothing is handed to what keeps the runs, nor to the runner;
/// - one line names the digest, at the level of a warning, and names each rule of the two findings that the check gives, apart from the use case;
/// - it names neither kind, neither node and no finding's message.
#[test]
fn a_live_revision_that_this_build_s_check_refuses_is_unavailable_and_said() {
    listen();
    let server = Server::default();
    let document = json!({
        "kinegraph": 1,
        "name": "orders",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "pay", "kind": "shop.pay@1"},
            {"id": "mail", "kind": "shop.mail@2"}
        ],
        "edges": [{"from": "start", "to": "pay"}, {"from": "pay", "to": "mail"}]
    });
    let orders = kept("orders", &document.to_string(), &[]);
    server
        .deployments
        .deploy(&shop(), std::slice::from_ref(&orders));
    let findings = checked(&document, &[]).unwrap_err();
    let start = server.start(&shop(), json!({"workflow": "orders"}));

    assert_eq!(start, Err(NotStarted::Unavailable));
    assert_eq!(server.runs.calls.counted().get("start"), None);
    assert_eq!(server.runner.carried(), []);
    let said = said_with(orders.digest.as_str());
    assert_eq!(said.len(), 1, "{said:?}");
    let (level, line) = &said[0];
    assert_eq!(*level, Level::Warn);
    assert_eq!(findings.len(), 2, "{findings:?}");
    for finding in &findings {
        assert!(line.contains(finding.rule.name()), "{line}");
        assert!(!line.contains(&finding.message), "{line}");
    }
    for stated in ["shop.pay", "shop.mail", "pay@", "mail"] {
        assert!(!line.contains(stated), "{line}");
    }
}
