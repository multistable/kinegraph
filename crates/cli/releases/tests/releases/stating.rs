// SPDX-License-Identifier: Apache-2.0
//! What `releases plan` and `releases deploy` state of a folder and of revisions (command line §8): each document in the order of the files' names, then each revision in the order given; the manifests of the kinds that the documents name, each once, as the given folder's own lock file holds it; how many scenarios passed, none where the folder holds none, and what `--evidence` gives in their place; `--prune` and `--labels`; and the next action of each.

use cli_runtime::{same_file, shell_word};
use kinegraph_cli_releases::Leaf;
use serde_json::{Value, json};

use crate::aids::{
    LOCK, commands, expecting, line_of, object, plain, refunded, refunding, written,
};
use crate::answering::{Answer, Answering};
use crate::shared::folder;

/// A lock file that holds a manifest of `shop.refund@1` other than [`LOCK`]'s, which says another description.
fn other_lock() -> String {
    LOCK.replace("Refund an order.", "Refund an order at once.")
}

/// A reply of `deploy`: the deployment numbered 7, which added the workflow `a`.
fn deployed() -> Value {
    json!({"number": 7, "changes": [{"change": "added", "workflow": "a", "revision": "sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"}]})
}

/// A folder is deployed with its documents, in the order of their files' names, then the stated revisions, the manifest of the kind that two of them name once, and how many of its scenarios passed; the reply is the result, and the next action reads the deployment by its number.
///
/// Scenario: a folder holds `a.workflow.json`, which names no kind of its own, `b.workflow.json` and `c.workflow.json`, which each name `shop.refund@1`, the lock file that holds its manifest, and two scenarios that pass; `releases deploy` is given the folder, `--revision old@sha256:abc`, `--prune` and `--labels '{"commit":"4b825dc"}'`.
///
/// Expected behavior:
/// - the server is asked once, with `workflows` the three documents as their files hold them, in that order, then `{name: "old", revision: "sha256:abc"}`; `manifests` the one manifest as the lock file holds it; `prune` true; `labels` the object given; `evidence` `{passed: 2}`;
/// - the line is the reply, and its next action is `kinegraph releases deployment 7`, of the same server and space.
#[test]
fn a_folder_is_deployed_with_its_documents_then_its_revisions() {
    let started = folder("afidwidtir");
    let refunds = started.join("refunds");
    written(&refunds, "c.workflow.json", refunding("c"));
    written(&refunds, "a.workflow.json", plain("a"));
    written(&refunds, "b.workflow.json", refunding("b"));
    written(&refunds, "kinds.lock.json", LOCK);
    written(
        &refunds,
        "a.scenario.json",
        expecting("a", "a.workflow.json", "completed"),
    );
    written(
        &refunds,
        "b.scenario.json",
        refunded("b", "b.workflow.json"),
    );
    let answering = Answering::with(&deployed());

    let words = json!({"folder": "refunds", "revision": ["old@sha256:abc"], "prune": true, "labels": r#"{"commit":"4b825dc"}"#});
    let line = line_of(Leaf::Deploy, &words, &started, &answering.address);

    let documents = ["a", "b", "c"].map(|name| {
        let text = if name == "a" {
            plain(name)
        } else {
            refunding(name)
        };
        json!({"document": object(&text)})
    });
    let [a, b, c] = documents;
    let manifest = object(LOCK)["kinds"][0].clone();
    assert_eq!(
        answering.asked(),
        json!({
            "workflows": [a, b, c, {"name": "old", "revision": "sha256:abc"}],
            "manifests": [manifest],
            "prune": true,
            "labels": {"commit": "4b825dc"},
            "evidence": {"passed": 2},
        })
    );
    assert_eq!(
        (&line["ok"], &line["result"]),
        (&json!(true), &deployed()),
        "{line}"
    );
    let server = line["server"]["value"].as_str().unwrap();
    assert_eq!(
        commands(&line),
        [format!(
            "kinegraph releases deployment 7 --server {server} --space shop"
        )]
    );
}

/// A folder that holds no scenario is planned with none passed, and the plan's next action deploys the folder as the system resolves it, quoted as a shell word, with `--prune`, where it was given neither `--labels` nor `--revision`.
///
/// Scenario: a folder named `with space` holds one document that names no kind of its own, the lock file that holds the manifest of `shop.refund@1`, which it does not name, and no scenario; `releases plan` is given it with `--prune`, then with `--labels '{}'`, then with `--revision b@sha256:1`.
///
/// Expected behavior:
/// - the server is asked `{workflows: [the document], prune: true, evidence: {passed: 0}}`, with no `manifests`, since no document names a kind of the lock file;
/// - the line's result is the reply, and its one next action is `kinegraph releases deploy '<the folder>' --prune`, of the same server and space;
/// - given `--labels`, or `--revision` beside the folder, the plan has no next action.
#[test]
fn a_folder_with_no_scenario_is_planned_with_none_passed() {
    let started = folder("afwnsipwnp");
    let spaced = started.join("with space");
    written(&spaced, "a.workflow.json", plain("a"));
    written(&spaced, "kinds.lock.json", LOCK);
    let planned = json!({"changes": []});
    let answering = Answering::each(vec![
        Answer::Reply(planned.clone()),
        Answer::Reply(planned.clone()),
        Answer::Reply(planned.clone()),
    ]);

    let pruned = line_of(
        Leaf::Plan,
        &json!({"folder": "with space", "prune": true}),
        &started,
        &answering.address,
    );
    let labelled = line_of(
        Leaf::Plan,
        &json!({"folder": "with space", "labels": "{}"}),
        &started,
        &answering.address,
    );
    let revised = line_of(
        Leaf::Plan,
        &json!({"folder": "with space", "revision": ["b@sha256:1"]}),
        &started,
        &answering.address,
    );

    let asked = answering.asked_each();
    assert_eq!(
        asked[0],
        json!({"workflows": [{"document": object(&plain("a"))}], "prune": true, "evidence": {"passed": 0}})
    );
    assert_eq!(asked[1]["labels"], json!({}));
    assert_eq!(pruned["result"], planned, "{pruned}");
    let server = pruned["server"]["value"].as_str().unwrap();
    let resolved = same_file(&spaced);
    assert_eq!(
        commands(&pruned),
        [format!(
            "kinegraph releases deploy {} --prune --server {server} --space shop",
            shell_word(&resolved.to_string_lossy())
        )]
    );
    assert_eq!(commands(&labelled), Vec::<String>::new(), "{labelled}");
    assert_eq!(
        asked[2]["workflows"][1],
        json!({"name": "b", "revision": "sha256:1"})
    );
    assert_eq!(commands(&revised), Vec::<String>::new(), "{revised}");
}

/// `--evidence` is the deployment's evidence as it is given, an empty object among them, no scenario is read, and the folder's document is sent as for any deployment.
///
/// Scenario: a folder holds one document and a scenario that holds no name, which `test` refuses; `releases deploy` is given the folder and `--evidence '{}'`.
///
/// Expected behavior:
/// - the server is asked once, with `{workflows: [the document], evidence: {}}`;
/// - the line is the reply.
#[test]
fn given_evidence_no_scenario_is_read() {
    let started = folder("genssir");
    written(&started, "a.workflow.json", plain("a"));
    written(
        &started,
        "b.scenario.json",
        r#"{"scenario":1,"document":"a.workflow.json"}"#,
    );
    let answering = Answering::with(&deployed());

    let words = json!({"folder": ".", "evidence": "{}"});
    let line = line_of(Leaf::Deploy, &words, &started, &answering.address);

    assert_eq!(
        answering.asked(),
        json!({"workflows": [{"document": object(&plain("a"))}], "evidence": {}})
    );
    assert_eq!(line["result"], deployed(), "{line}");
}

/// The manifests are the given folder's own lock file's, each once, though a document of the folder is a link to one beside another lock file, which the check reads it beside, and reads first.
///
/// Scenario: a folder `own` holds `a.workflow.json`, a link to a document of the folder `other` that names `shop.refund@1`, beside a lock file that holds another manifest of that kind and version; `b.workflow.json`, which names `shop.refund@1` too; and the lock file that holds its manifest; `releases plan` is given `own`.
///
/// Expected behavior:
/// - the server is asked once, with `workflows` the two documents, the link's first, `manifests` the one manifest as the lock file of `own` holds it, and `evidence` `{passed: 0}`;
/// - the line is the reply.
#[test]
fn the_manifests_are_the_given_folder_s_own_lock_file_s() {
    let started = folder("tmatgfsolfs");
    let (own, other) = (started.join("own"), started.join("other"));
    let linked = written(&other, "a.workflow.json", refunding("a"));
    written(&other, "kinds.lock.json", other_lock());
    std::fs::create_dir(&own).unwrap();
    std::os::unix::fs::symlink(&linked, own.join("a.workflow.json")).unwrap();
    written(&own, "b.workflow.json", refunding("b"));
    written(&own, "kinds.lock.json", LOCK);
    let answering = Answering::with(&deployed());

    let words = json!({"folder": "own"});
    let line = line_of(Leaf::Plan, &words, &started, &answering.address);

    let [a, b] = ["a", "b"].map(|name| json!({"document": object(&refunding(name))}));
    assert_eq!(
        answering.asked(),
        json!({
            "workflows": [a, b],
            "manifests": [object(LOCK)["kinds"][0].clone()],
            "evidence": {"passed": 0},
        })
    );
    assert_eq!(line["result"], deployed(), "{line}");
}

/// A folder whose one document is a link to another folder's sends the manifests that its own lock file holds, which the check did not read.
///
/// Scenario: a folder `own` holds `a.workflow.json`, a link to a document of the folder `other` that names `shop.refund@1`, beside a lock file that holds another manifest of that kind and version, and a lock file of its own that holds the manifest of [`LOCK`]; `releases plan` is given `own`.
///
/// Expected behavior:
/// - the server is asked once, with `workflows` the one document, `manifests` the one manifest as the lock file of `own` holds it, and `evidence` `{passed: 0}`;
/// - the line is the reply.
#[test]
fn a_folder_of_links_alone_sends_its_own_lock_file_s_manifests() {
    let started = folder("afolasolfm");
    let (own, other) = (started.join("own"), started.join("other"));
    let linked = written(&other, "a.workflow.json", refunding("a"));
    written(&other, "kinds.lock.json", other_lock());
    std::fs::create_dir(&own).unwrap();
    std::os::unix::fs::symlink(&linked, own.join("a.workflow.json")).unwrap();
    written(&own, "kinds.lock.json", LOCK);
    let answering = Answering::with(&deployed());

    let words = json!({"folder": "own"});
    let line = line_of(Leaf::Plan, &words, &started, &answering.address);

    assert_eq!(
        answering.asked(),
        json!({
            "workflows": [{"document": object(&refunding("a"))}],
            "manifests": [object(LOCK)["kinds"][0].clone()],
            "evidence": {"passed": 0},
        })
    );
    assert_eq!(line["result"], deployed(), "{line}");
}

/// Given `--revision` and no folder, a leaf reads no folder, states no evidence, and a plan has no next action of its own.
///
/// Scenario: the folder in which the program was started holds a document that the check refuses; `releases deploy` is given `--revision a@sha256:1` and `--revision b@x@y`, then `releases plan` is given `--revision a@sha256:1`.
///
/// Expected behavior:
/// - the deployment asks `{workflows: [{name: "a", revision: "sha256:1"}, {name: "b", revision: "x@y"}]}`, each split at its first `@`, and nothing else;
/// - the plan's result is the reply, with no next action.
#[test]
fn revisions_alone_read_no_folder() {
    let started = folder("rarnf");
    written(
        &started,
        "a.workflow.json",
        plain("a").replacen('{', r#"{"colour":"red","#, 1),
    );
    let answering = Answering::each(vec![
        Answer::Reply(deployed()),
        Answer::Reply(json!({"changes": []})),
    ]);

    let deployment = line_of(
        Leaf::Deploy,
        &json!({"revision": ["a@sha256:1", "b@x@y"]}),
        &started,
        &answering.address,
    );
    let plan = line_of(
        Leaf::Plan,
        &json!({"revision": ["a@sha256:1"]}),
        &started,
        &answering.address,
    );

    let asked = answering.asked_each();
    assert_eq!(
        asked[0],
        json!({"workflows": [{"name": "a", "revision": "sha256:1"}, {"name": "b", "revision": "x@y"}]})
    );
    assert_eq!(deployment["result"], deployed(), "{deployment}");
    assert_eq!(
        (&plan["result"], commands(&plan)),
        (&json!({"changes": []}), Vec::new()),
        "{plan}"
    );
}
