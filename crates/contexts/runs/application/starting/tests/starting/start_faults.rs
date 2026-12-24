// SPDX-License-Identifier: Apache-2.0
//! What `start` answers where what keeps the runs or the deployments does not serve it, holds what cannot be read back, or keeps a live revision that this build's check refuses: never a run that is not kept, and never the runner asked.

use kinegraph_starting::NotStarted;
use log::Level;
use serde_json::json;

use crate::keeping_deployments;
use crate::keeping_deployments::Fault as DeployedFault;
use crate::keeping_runs::{Fault, Keeping};
use crate::kept_texts::{checked, kept};
use crate::planted::{Deployments, DeploymentsFault, Runs, RunsFault};
use crate::said::{listen, said_with};
use crate::{Server, shop};

/// What keeps the runs answers a start as its fault says: one that did not serve the call is `Unavailable`, and one whose holding cannot be read back, or that answers what it never answers a start, a run that is not kept or one that ended, is `Unreadable`.
///
/// Scenario: in `shop`, where `orders` is live, `orders` is started with a key and with none over what keeps the runs, with each fault in turn: of the adapter in memory, unavailable and unreadable at every call, and unavailable at every keep; and planted over it, a keep answered as of a run that is not kept, and as of one that ended.
///
/// Expected behavior:
/// - each is answered as the list in the test says, with a key and with none;
/// - the runner is asked to carry out no run.
#[test]
fn a_fault_of_what_keeps_the_runs_answers_the_start_as_unavailable_or_unreadable() {
    let adapter = |fault| Runs::over(Keeping::with(fault));
    let planted = |fault| {
        let runs = Runs::default();
        runs.plant(fault);
        runs
    };
    let faults = [
        (
            "unavailable",
            adapter(Fault::Unavailable),
            NotStarted::Unavailable,
        ),
        (
            "unreadable",
            adapter(Fault::Unreadable),
            NotStarted::Unreadable,
        ),
        (
            "keep unavailable",
            adapter(Fault::KeepUnavailable),
            NotStarted::Unavailable,
        ),
        (
            "no run",
            planted(RunsFault::StartNoRun),
            NotStarted::Unreadable,
        ),
        (
            "ended",
            planted(RunsFault::StartEnded),
            NotStarted::Unreadable,
        ),
    ];
    for (fault, runs, answered) in faults {
        let (server, _) = Server::shop();
        let server = Server { runs, ..server };
        for body in [
            json!({"workflow": "orders", "key": "order-7"}),
            json!({"workflow": "orders"}),
        ] {
            let start = server.start(&shop(), body.clone());

            assert_eq!(start, Err(answered.clone()), "{fault} {body}");
        }
        assert_eq!(server.runner.carried(), [], "{fault}");
    }
}

/// What keeps the deployments answers a start as its fault says, at the live revision or at its texts: one that did not serve the call is `Unavailable`, and one whose holding cannot be read back, whose live revision is kept under no digest, or whose texts are not the revision kept, is `Unreadable`.
///
/// Scenario: in `shop`, `orders` is started over what keeps the deployments with each fault in turn: of the adapter in memory, unavailable and unreadable at every call; and planted over it, with `orders` live, unavailable when the revision's texts are asked for, a live revision answered by a digest under which none is kept, and a document given back as a text that is no JSON.
///
/// Expected behavior:
/// - each is answered as the list in the test says;
/// - nothing is handed to what keeps the runs, nor to the runner.
#[test]
fn a_fault_of_what_keeps_the_deployments_answers_the_start_as_unavailable_or_unreadable() {
    let adapter = |fault| Deployments::over(keeping_deployments::Keeping::with(fault));
    let planted = |fault| {
        let (server, _) = Server::shop();
        server.deployments.plant(fault);
        server.deployments
    };
    let faults = [
        (
            "unavailable",
            adapter(DeployedFault::Unavailable),
            NotStarted::Unavailable,
        ),
        (
            "unreadable",
            adapter(DeployedFault::Unreadable),
            NotStarted::Unreadable,
        ),
        (
            "texts unavailable",
            planted(DeploymentsFault::RevisionsUnavailable),
            NotStarted::Unavailable,
        ),
        (
            "kept nowhere",
            planted(DeploymentsFault::LiveUnkept),
            NotStarted::Unreadable,
        ),
        (
            "not JSON",
            planted(DeploymentsFault::NotJson),
            NotStarted::Unreadable,
        ),
    ];
    for (fault, deployments, answered) in faults {
        let server = Server {
            deployments,
            ..Server::default()
        };
        let start = server.start(&shop(), json!({"workflow": "orders"}));

        assert_eq!(start, Err(answered), "{fault}");
        assert_eq!(server.runs.calls.of("start"), 0, "{fault}");
        assert_eq!(server.runner.carried(), [], "{fault}");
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
