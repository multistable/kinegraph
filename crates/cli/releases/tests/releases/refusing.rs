// SPDX-License-Identifier: Apache-2.0
//! What refuses `releases plan` and `releases deploy` before they ask, and what they carry of what the server answers (command line §2, §8): a folder that is a file, that is not there, that holds no document or that the system refuses to list; a folder of links alone whose own lock file is no lock; what `check` of it refuses, before the rehearsals and with `--evidence` too; what `test` of it refuses, and what it meets that no reason names; a plan that holds a refusal, which is the refusal that `deploy` of the same answers; and the forms of a revision and of a deployment's number.

use std::collections::HashMap;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use cli_client::{Asking, Fault, Files, Variables};
use cli_runtime::{Expected, cut_path};
use graphs::WorkflowName;
use kinegraph_cli_releases::Leaf;
use output::{Problem, Refusal};
use releases::GivenReason;
use serde_json::{Value, json};

use crate::aids::{LOCK, expecting, line_of, plain, refunding, written};
use crate::answering::{Answer, Answering, Unasked};
use crate::shared::folder;

/// Returns the line of `leaf` run with `words` from `started` against a server that is to be asked nothing, and how many connections that server accepted.
fn unasked(leaf: Leaf, words: &Value, started: &Path) -> (Value, usize) {
    let server = Unasked::listening();
    let line = line_of(leaf, words, started, &server.address);
    (line, server.accepted())
}

/// Returns the details of what `check` is refused for, given `path` from the folder `started`.
fn check_details(path: &str, started: &Path) -> Value {
    let args = json!({"path": [path]});
    let started = started.to_owned();
    let ran = cli_graphs::Leaf::Check.ran(args.as_object().unwrap(), &|| Some(started.clone()));
    Value::Object(ran.unwrap_err().details())
}

/// A folder that is a file is `invalid_argument` of `folder`, one where nothing stands is `no_file` at its path, and one that holds no document is refused as `check` of it is; none asks the server.
///
/// Scenario: the folder in which the program was started holds the file `a.workflow.json` and the folder `empty`, which holds nothing; `releases deploy` is given `a.workflow.json`, then `missing`, then `empty`.
///
/// Expected behavior:
/// - the first is refused as `invalid_argument` of `folder`, expected `a folder`;
/// - the second as `no_file` at the path of `missing` in the folder;
/// - the third as `no_file`, with the details of `check empty`;
/// - the server accepts no connection.
#[test]
fn a_file_in_place_of_a_folder_and_nothing_there_are_refused() {
    let started = folder("afipoafantar");
    written(&started, "a.workflow.json", plain("a"));
    std::fs::create_dir(started.join("empty")).unwrap();

    let (file, file_unasked) = unasked(
        Leaf::Deploy,
        &json!({"folder": "a.workflow.json"}),
        &started,
    );
    let (missing, missing_unasked) = unasked(Leaf::Deploy, &json!({"folder": "missing"}), &started);
    let (empty, empty_unasked) = unasked(Leaf::Deploy, &json!({"folder": "empty"}), &started);

    assert_eq!(
        (&file["error"]["reason"], &file["error"]["details"]),
        (
            &json!("invalid_argument"),
            &json!({"argument": "folder", "expected": "a folder"})
        ),
        "{file}"
    );
    assert_eq!(
        (&missing["error"]["reason"], &missing["error"]["details"]),
        (
            &json!("no_file"),
            &json!({"path": cut_path(&started.join("missing"))})
        ),
        "{missing}"
    );
    assert_eq!(
        (&empty["error"]["reason"], &empty["error"]["details"]),
        (&json!("no_file"), &check_details("empty", &started)),
        "{empty}"
    );
    assert_eq!([file_unasked, missing_unasked, empty_unasked], [0, 0, 0]);
}

/// A folder that holds no document, named as `.`, through a link or by its name, is refused as `check` of the same word is: `no_file`, with the folder's path as the system resolves it.
///
/// Scenario: a folder holds the folder `empty`, which holds nothing, and `linked`, a link to `empty`; `releases plan` and `releases deploy` are each given `.` from inside `empty`, then `linked` and `empty` from the first folder.
///
/// Expected behavior:
/// - each line is `no_file`, with the details of `check` given the same word from the same folder, which name `empty` as the system resolves it;
/// - the server accepts no connection.
#[test]
fn a_folder_that_holds_no_document_is_refused_as_check_refuses_it() {
    let started = folder("afthndiraacri");
    let empty = started.join("empty");
    std::fs::create_dir(&empty).unwrap();
    std::os::unix::fs::symlink(&empty, started.join("linked")).unwrap();
    let asked = [(".", &empty), ("linked", &started), ("empty", &started)];

    let lines = [Leaf::Plan, Leaf::Deploy].map(|leaf| {
        asked.map(|(word, from)| (word, from, unasked(leaf, &json!({"folder": word}), from)))
    });

    let resolved = json!({"path": cut_path(&std::fs::canonicalize(&empty).unwrap())});
    for (word, from, (line, accepted)) in lines.iter().flatten() {
        assert_eq!(
            (
                &line["error"]["reason"],
                &line["error"]["details"],
                *accepted
            ),
            (&json!("no_file"), &check_details(word, from), 0),
            "{word}: {line}"
        );
        assert_eq!(line["error"]["details"], resolved, "{word}");
    }
}

/// A folder that may be entered and not listed, named as `.`, through a link or by its name, is refused as `check` of the same word is: `read_refused`, with the folder's path as the system resolves it.
///
/// Scenario: a folder holds the folder `locked`, which its owner may search and not list, and `linked`, a link to `locked`; `releases plan` and `releases deploy` are each given `.` from inside `locked`, then `linked` and `locked` from the first folder. The test needs a user whom the system holds to a folder's mode, and so not root: where `locked` can be listed all the same, it fails, and says so.
///
/// Expected behavior:
/// - each line is `read_refused`, with the details of `check` given the same word from the same folder, which name `locked` as the system resolves it;
/// - the server accepts no connection.
#[test]
fn a_folder_that_may_be_entered_and_not_listed_is_refused_as_check_refuses_it() {
    let started = folder("aftmbeanliraacri");
    let locked = started.join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::os::unix::fs::symlink(&locked, started.join("linked")).unwrap();
    let resolved = cut_path(&std::fs::canonicalize(&locked).unwrap());
    let asked = [(".", &locked), ("linked", &started), ("locked", &started)];
    std::fs::set_permissions(&locked, Permissions::from_mode(0o300)).unwrap();

    let listed = std::fs::read_dir(&locked).is_ok();
    let lines = [Leaf::Plan, Leaf::Deploy].map(|leaf| {
        asked.map(|(word, from)| {
            let (line, accepted) = unasked(leaf, &json!({"folder": word}), from);
            (word, line, accepted, check_details(word, from))
        })
    });
    std::fs::set_permissions(&locked, Permissions::from_mode(0o700)).unwrap();

    assert!(
        !listed,
        "the test needs a user whom the system holds to a folder's mode, and so not root"
    );
    for (word, line, accepted, checked) in lines.iter().flatten() {
        assert_eq!(
            (
                &line["error"]["reason"],
                &line["error"]["details"],
                *accepted
            ),
            (&json!("read_refused"), checked, 0),
            "{word}: {line}"
        );
        assert_eq!(line["error"]["details"]["path"], resolved, "{word}");
    }
}

/// A folder whose documents are all links to another folder's, with a lock file of its own that is no lock, is refused as `document_refused`, though `check` of it passes, since the leaves read the folder's own lock file for the manifests; the server is asked nothing.
///
/// Scenario: a folder `own` holds `a.workflow.json`, a link to a document of the folder `other` that names `shop.refund@1`, beside the lock file that holds its manifest, and a lock file of its own that is not JSON; `check own` is run, then `releases plan` and `releases deploy` are given `own`.
///
/// Expected behavior:
/// - `check own` passes;
/// - each leaf's line is `document_refused`, of a count of 1;
/// - the server accepts no connection.
#[test]
fn a_folder_of_links_alone_whose_own_lock_file_is_no_lock_is_refused() {
    let started = folder("afolawolfinlir");
    let (own, other) = (started.join("own"), started.join("other"));
    let linked = written(&other, "a.workflow.json", refunding("a"));
    written(&other, "kinds.lock.json", LOCK);
    std::fs::create_dir(&own).unwrap();
    std::os::unix::fs::symlink(&linked, own.join("a.workflow.json")).unwrap();
    written(&own, "kinds.lock.json", "no lock");
    let args = json!({"path": ["own"]});
    let from = started.clone();

    let checked = cli_graphs::Leaf::Check.ran(args.as_object().unwrap(), &|| Some(from.clone()));
    let lines =
        [Leaf::Plan, Leaf::Deploy].map(|leaf| unasked(leaf, &json!({"folder": "own"}), &started));

    assert!(checked.is_ok(), "{checked:?}");
    for (line, accepted) in lines {
        assert_eq!(
            (
                &line["error"]["reason"],
                &line["error"]["details"]["count"],
                accepted
            ),
            (&json!("document_refused"), &json!(1), 0),
            "{line}"
        );
    }
}

/// What `check` of the folder refuses refuses the leaf as `check` would, and the server is asked nothing.
///
/// Scenario: a folder holds a document with a field that it does not take; `releases plan` is given it.
///
/// Expected behavior:
/// - the line is refused as `document_refused`, of a count of 1;
/// - the server accepts no connection.
#[test]
fn a_document_that_the_check_refuses_asks_nothing() {
    let started = folder("adttcran");
    written(
        &started,
        "a.workflow.json",
        plain("a").replacen('{', r#"{"colour":"red","#, 1),
    );

    let (line, accepted) = unasked(Leaf::Plan, &json!({"folder": "."}), &started);

    assert_eq!(
        (&line["error"]["reason"], &line["error"]["details"]["count"]),
        (&json!("document_refused"), &json!(1)),
        "{line}"
    );
    assert_eq!(accepted, 0);
}

/// What `test` of the folder refuses refuses the leaf as `test` would, and the server is asked nothing.
///
/// Scenario: one folder holds a document and a scenario that expects its run to fail, which does not pass; another holds a document and a scenario with no name, which does not fit; `releases deploy` is given each.
///
/// Expected behavior:
/// - the first is refused as `not_passed`, the second as `scenario_refused`;
/// - the server accepts no connection.
#[test]
fn a_scenario_that_does_not_pass_or_fit_asks_nothing() {
    let failing = folder("asdnpofan-failing");
    written(&failing, "a.workflow.json", plain("a"));
    written(
        &failing,
        "a.scenario.json",
        expecting("a", "a.workflow.json", "failed"),
    );
    let nameless = folder("asdnpofan-nameless");
    written(&nameless, "a.workflow.json", plain("a"));
    written(
        &nameless,
        "a.scenario.json",
        r#"{"scenario":1,"document":"a.workflow.json"}"#,
    );

    let (not_passed, first) = unasked(Leaf::Deploy, &json!({"folder": "."}), &failing);
    let (unfit, second) = unasked(Leaf::Deploy, &json!({"folder": "."}), &nameless);

    assert_eq!(
        not_passed["error"]["reason"],
        json!("not_passed"),
        "{not_passed}"
    );
    assert_eq!(
        unfit["error"]["reason"],
        json!("scenario_refused"),
        "{unfit}"
    );
    assert_eq!([first, second], [0, 0]);
}

/// The check comes before the rehearsals, and `--evidence` does not spare the check: a folder whose document the check refuses is `document_refused`, whatever its scenarios hold, and with `--evidence` too.
///
/// Scenario: a folder holds a document with a field that it does not take and a scenario of it that expects its run to fail; `releases plan` and `releases deploy` are given it, then `releases deploy` with `--evidence '{}'`.
///
/// Expected behavior:
/// - each line is refused as `document_refused`, of a count of 1;
/// - the server accepts no connection.
#[test]
fn the_check_comes_first_and_evidence_does_not_spare_it() {
    let started = folder("tccfaednsi");
    written(
        &started,
        "a.workflow.json",
        plain("a").replacen('{', r#"{"colour":"red","#, 1),
    );
    written(
        &started,
        "a.scenario.json",
        expecting("a", "a.workflow.json", "failed"),
    );
    let folder = json!({"folder": "."});

    let lines = [
        unasked(Leaf::Plan, &folder, &started),
        unasked(Leaf::Deploy, &folder, &started),
        unasked(
            Leaf::Deploy,
            &json!({"folder": ".", "evidence": "{}"}),
            &started,
        ),
    ];

    for (line, accepted) in &lines {
        assert_eq!(
            (
                &line["error"]["reason"],
                &line["error"]["details"]["count"],
                *accepted
            ),
            (&json!("document_refused"), &json!(1), 0),
            "{line}"
        );
    }
}

/// What `test` of the folder meets that no reason names is no line: the program says it, as it says it of `test`.
///
/// Scenario: a folder holds a document and a scenario with one arrival, a request to stop, which this build does not carry out; `releases plan` is given it.
///
/// Expected behavior:
/// - the program makes no line, and what it says names `/arrivals/0`;
/// - the server accepts no connection.
#[test]
fn what_no_reason_names_is_said_with_no_line() {
    let started = folder("wnrniswnl");
    written(&started, "a.workflow.json", plain("a"));
    written(
        &started,
        "a.scenario.json",
        r#"{"scenario":1,"name":"a","document":"a.workflow.json","arrivals":[{"stop":{}}]}"#,
    );
    let server = Unasked::listening();
    let mut args = json!({"folder": ".", "server": server.address, "space": "shop"});
    let args = args.as_object_mut().unwrap();
    let variables = HashMap::new();
    let asking = Asking {
        judged: Variables::judged(&variables, |member| args.contains_key(member)).unwrap(),
        variables: &variables,
        files: Files {
            folder: &|| Some(started.clone()),
            input: None,
        },
    };

    let made = cli_client::line(
        &Leaf::Plan,
        &Leaf::Plan.description().unwrap(),
        args,
        asking,
    );

    let Err(Fault::Unnamed(said)) = made else {
        panic!(
            "not what no reason names: {:?}",
            made.map(|line| line.text())
        );
    };
    assert!(said.to_string().contains("`/arrivals/0`"), "{said}");
    assert_eq!(server.accepted(), 0);
}

/// A plan that holds a refusal is the refusal that `deploy` of the same answers, `deployment_refused` with the refusal as its details.
///
/// Scenario: a server answers `releases plan --revision a@sha256:1` with a plan that holds a refusal, at the stage `given`, `digest_unknown` of `a`; another answers `releases deploy --revision a@sha256:1` with the problem that the server makes of that refusal.
///
/// Expected behavior:
/// - the two lines are equal but for `command` and the next action that describes each leaf;
/// - each is refused as `deployment_refused`, with the refusal as its details.
#[test]
fn a_plan_that_holds_a_refusal_is_deploy_s_refusal() {
    let started = folder("apthariddr");
    let refusal = releases::Refusal::Given {
        reasons: vec![GivenReason::DigestUnknown {
            workflows: vec![WorkflowName::written("a").unwrap()],
        }],
    };
    let written_refusal = serde_json::to_value(&refusal).unwrap();
    let problem = serde_json::to_value(Problem::from(Refusal::DeploymentRefused(refusal))).unwrap();
    let answering = Answering::each(vec![
        Answer::Reply(json!({"refusal": written_refusal})),
        Answer::Problem(problem),
    ]);
    let words = json!({"revision": ["a@sha256:1"]});

    let mut plan = line_of(Leaf::Plan, &words, &started, &answering.address);
    let mut deploy = line_of(Leaf::Deploy, &words, &started, &answering.address);

    assert_eq!(answering.asked_each().len(), 2);
    assert_eq!(
        (&plan["error"]["reason"], &plan["error"]["details"]),
        (&json!("deployment_refused"), &written_refusal),
        "{plan}"
    );
    for (line, path) in [
        (&mut plan, "releases plan"),
        (&mut deploy, "releases deploy"),
    ] {
        assert_eq!(line["command"], json!(format!("kinegraph {path}")));
        line["command"] = Value::Null;
        let described = (line["next_actions"].as_array_mut().unwrap().iter_mut())
            .find(|action| action["command"] == json!(format!("kinegraph describe {path}")))
            .unwrap();
        *described = Value::Null;
    }
    assert_eq!(plan, deploy);
}

/// A revision is judged by its form as its word is read: a workflow's name before its first `@`, as `WorkflowName::written` reads one, and text after it; and a deployment's number as a whole one, from 1, within 32 bits.
///
/// Scenario: `--revision` is read as `a@sha256:1`, `b-2@x@y`, `@sha256:1`, `a@`, `a`, `Refunds@x`, `a--b@x` and `a b@x`, and as a workflow's name of 63 letters and of 64, each before `@x`; a deployment's number as `1`, `0`, `4294967296` and `01x`.
///
/// Expected behavior:
/// - `a@sha256:1`, `b-2@x@y` and the one of 63 letters are their texts, and the others, of which the last four open with no workflow's name, are refused, saying `a revision, written` and its form, with the form of a workflow's name;
/// - `1` is the number 1, and the other three are refused, saying a whole number of a deployment, from 1.
#[test]
fn a_revision_and_a_number_are_judged_by_their_forms() {
    let [longest, past] = [63, 64].map(|letters| format!("{}@x", "a".repeat(letters)));
    let revisions = [
        "a@sha256:1",
        "b-2@x@y",
        "@sha256:1",
        "a@",
        "a",
        "Refunds@x",
        "a--b@x",
        "a b@x",
        &longest,
        &past,
    ]
    .map(|value| Leaf::Deploy.judged("revision", value));
    let numbers =
        ["1", "0", "4294967296", "01x"].map(|value| Leaf::Deployment.judged("number", value));

    let revision = Err(Expected(
        "a revision, written `<workflow>@<digest>`, the workflow's name groups of lower-case letters and digits, joined by single hyphens, 63 characters at most".to_owned(),
    ));
    assert_eq!(
        revisions,
        [
            Ok(json!("a@sha256:1")),
            Ok(json!("b-2@x@y")),
            revision.clone(),
            revision.clone(),
            revision.clone(),
            revision.clone(),
            revision.clone(),
            revision.clone(),
            Ok(json!(longest)),
            revision
        ]
    );
    let number = Err(Expected(
        "a whole number of a deployment, from 1".to_owned(),
    ));
    assert_eq!(
        numbers,
        [Ok(json!(1)), number.clone(), number.clone(), number]
    );
}
