// SPDX-License-Identifier: Apache-2.0
//! Each leaf's result against the schema that it names, among them what `runs read` gives of a record, and what `releases plan`, `releases deploy` and `releases deployment` give of a plan and of a deployment, each whole and cut.

use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU32, NonZeroU64};

use access::Whoami;
use graphs::{Digest, WorkflowName};
use kinegraph_output::{
    ChangeWord, Checked, Converted, ConvertedChange, ConvertedLeft, ConvertedWhat, CutChanges,
    CutRecord, CutRun, DeployResult, DeploymentResult, Described, FirstWord, Group, KindFrom,
    LeafResult, LeftWhat, ListedKind, ListedKinds, Listing, LockedKinds, Migrated, NewFile,
    NoneFailed, PlanResult, Program, ReadResult, ShownKind, Tested, Version, WrittenProject,
    generated,
};
use releases::{Change, DeployReply, Deployment, Labels};
use serde_json::{Value, json};

use crate::doctor::checks::none_failed;
use crate::schemas::{complaints_at, complaints_of_at, schema_at};

/// `check`'s result of two documents.
const TWO_DOCUMENTS: Checked = Checked {
    documents: NonZeroU32::MIN.saturating_add(1),
};

/// Returns the results of `kinds lock`, `kinds list` and `kinds show`, each beside the name of its schema: `kinds lock`'s that wrote a file, `kinds list`'s of two items with `next` and of none, and `kinds show`'s with its manifest and with none.
fn kinds_results() -> [(&'static str, Value); 5] {
    let digest = || format!("sha256:{}", "0".repeat(64)).parse().unwrap();
    [
        named(&LockedKinds {
            path: "/srv/refunds/kinds.lock.json".to_owned(),
            count: 1,
            written: true,
        }),
        named(&listed_kinds()),
        named(&ListedKinds {
            kinds: Vec::new(),
            next: None,
        }),
        named(&ShownKind {
            manifest: json!({"manifest": 1, "kind": "shop.refund"})
                .as_object()
                .cloned(),
            digest: digest(),
            from: KindFrom::Lock,
        }),
        named(&ShownKind {
            manifest: None,
            digest: digest(),
            from: KindFrom::Build,
        }),
    ]
}

/// Returns what `init` gives of a folder and two of its files.
fn written_project() -> WrittenProject {
    WrittenProject {
        folder: "/srv/order-refunds".to_owned(),
        files: vec![
            "kinegraph.toml".to_owned(),
            "order-refunds.workflow.json".to_owned(),
        ],
    }
}

/// Returns what `convert` gives of three files: of a document of the old format, one change and one thing left, with its lines; of an old scenario, one node with no stub, of which the old file holds nothing; and of a document of this format, the file and what it is alone.
fn converted() -> [Converted; 3] {
    let line = NonZeroU32::new(12).unwrap();
    let new = |changes, left, lines| NewFile {
        to: "/srv/new/refunds.workflow.json".to_owned(),
        changes: Vec::from_iter(changes),
        changes_count: 1,
        left: Vec::from_iter(left),
        left_count: 1,
        lines,
    };
    let of = |what, new| Converted {
        from: "/srv/old/refunds.json".to_owned(),
        what,
        new,
    };
    let dropped = ConvertedChange {
        change: ChangeWord::Dropped,
        line: Some(line),
        pointer: Some("/language".parse().unwrap()),
        node: None,
    };
    let answered = ConvertedChange {
        change: ChangeWord::AnsweredOtherwise,
        line: None,
        pointer: None,
        node: Some("send_the_answer".to_owned()),
    };
    let left = ConvertedLeft {
        line,
        pointer: "/graph/nodes/0/type".parse().unwrap(),
        what: LeftWhat::Kind,
    };
    [
        of(
            ConvertedWhat::Document,
            Some(new(Some(dropped), Some(left), Some(vec![1, 0]))),
        ),
        of(
            ConvertedWhat::Scenario,
            Some(new(Some(answered), None, None)),
        ),
        of(ConvertedWhat::Document, None),
    ]
}

/// Returns a page of `kinds list` of two items, one with a description and one without, with `next`.
fn listed_kinds() -> ListedKinds {
    let item = |version: &str, description: Option<&str>| ListedKind {
        kind: graphs::KindName("shop.refund".to_owned()),
        version: graphs::KindVersion(version.to_owned()),
        shape: "effect".to_owned(),
        description: description.map(str::to_owned),
        digest: format!("sha256:{}", "a".repeat(64)).parse().unwrap(),
        from: KindFrom::Lock,
    };
    ListedKinds {
        kinds: vec![item("1", Some("Refund an order.")), item("2", None)],
        next: graphs::KindAndVersion::written("shop.refund@2"),
    }
}

/// Returns the complaints of the schema that `name` names, a file among the published schemas and after it, where it has one, `#/$defs/<Name>`, about `value`.
fn complaints_of_named(name: &str, value: &Value) -> Result<Vec<String>, String> {
    let (file, definition) = name
        .split_once("#/$defs/")
        .map_or((name, None), |(file, definition)| (file, Some(definition)));
    let path = format!("contracts/schemas/{file}");
    if !generated().iter().any(|written| written.path == path) {
        return Err(format!("the crate writes no {path}"));
    }
    schema_at(&path)?;
    definition.map_or_else(
        || complaints_at(&path, value),
        |definition| complaints_of_at(&path, definition, value),
    )
}

/// Returns the name of `T`'s schema, and `value` as JSON.
fn named<T: LeafResult>(value: &T) -> (&'static str, Value) {
    (T::SCHEMA, serde_json::to_value(value).unwrap())
}

/// Each leaf's result names a schema that is published, and its value passes it.
///
/// Scenario: the schemas that `whoami`'s reply, `describe`'s result, `doctor`'s checks of which none failed, the program's version, the listing, `migrate`'s result, `check`'s result, `test`'s result, `init`'s result, `convert`'s, the results of `kinds lock`, `kinds list` and `kinds show`, the reply of `start` that `runs start` gives, the reply of `message` that `runs message` gives, and what `runs read` gives name are looked up among the files that the crate generates, and a value of each is validated against its own: the listing of first words, `migrate`'s result with the version that it found and without, `check`'s of two documents, `test`'s of two scenarios that passed, `init`'s of a folder and two files, `convert`'s of a document and of a scenario of the old format and of a document of this format, `kinds lock`'s that wrote a file, `kinds list`'s of two items, one with no description, with `next` and of none, `kinds show`'s with its manifest and with none, `start`'s reply with each verdict, `message`'s with each, and of `runs read` the reply of a whole record and of an update in which nothing changed, each whole, then a record cut to what fits a line, of a run that has ended and of an update that holds no run; then of `releases plan` a plan of an added and a retired workflow, of `releases deploy` its deployment's reply and of `releases deployment` the deployment, each whole, and each cut to how many of its changes are of each `change`, the deployment's with its number.
///
/// Expected behavior:
/// - each name is a file that the crate writes under `contracts/schemas/`, with a definition in it where the name gives one;
/// - each value passes its schema;
/// - a cut record with no `counts`, or with a count that is a text, does not pass what `runs read` names, and a cut plan or deployment with no `counts`, or with a count that is a text, does not pass what any of the three leaves of releases names;
/// - `whoami`'s reply does not pass the schema that `doctor`'s checks name, and a count of documents that is a text does not pass what `check` names, nor a count of scenarios that is a text what `test` names, so the names are not judged by a schema that takes anything.
#[test]
fn each_leaf_result_names_a_published_schema() {
    let reply = Whoami::Development {
        deployed: BTreeSet::from(["team-a".parse().unwrap()]),
    };
    let results = [
        named(&reply),
        named(&Described::Program {
            program: Program::of("1.2.3", "Apache-2.0"),
        }),
        named(&none_failed()),
        named(&Version {
            version: "0.1.0".to_owned(),
        }),
        named(&Listing::Groups(vec![Group {
            first_words: vec![FirstWord {
                word: "serve".to_owned(),
                description: "Start a server.".to_owned(),
            }],
        }])),
        named(&Migrated {
            left: 1,
            found: Some(0),
        }),
        named(&Migrated {
            left: 1,
            found: None,
        }),
        named(&TWO_DOCUMENTS),
        named(&Tested { passed: 2 }),
    ]
    .into_iter()
    .chain([named(&written_project())])
    .chain(converted().iter().map(named))
    .chain(kinds_results())
    .chain(crate::client_values::start_replies().iter().map(named))
    .chain(crate::client_values::message_replies().iter().map(named))
    .chain(
        (crate::client_values::read_replies().into_iter())
            .map(|reply| named(&ReadResult::Whole(Box::new(reply)))),
    )
    .chain(cut_records().iter().map(named))
    .chain(released())
    .collect::<Vec<_>>();

    for (name, value) in &results {
        assert_eq!(complaints_of_named(name, value), Ok(Vec::new()), "{name}");
    }
    let reply = serde_json::to_value(&reply).unwrap();
    for (schema, unlike) in [
        (NoneFailed::SCHEMA, reply),
        (Checked::SCHEMA, json!({"documents": "2"})),
        (Tested::SCHEMA, json!({"passed": "2"})),
    ] {
        assert_ne!(
            complaints_of_named(schema, &unlike),
            Ok(Vec::new()),
            "{schema}"
        );
    }
    for unlike in [
        json!({"number": 3}),
        json!({"number": 3, "counts": {"firings": "2"}}),
    ] {
        assert_ne!(
            complaints_of_named(ReadResult::SCHEMA, &unlike),
            Ok(Vec::new()),
            "{unlike}"
        );
    }
    for unlike in [json!({"number": 3}), json!({"counts": {"added": "2"}})] {
        for schema in [
            PlanResult::SCHEMA,
            DeployResult::SCHEMA,
            DeploymentResult::SCHEMA,
        ] {
            assert_ne!(
                complaints_of_named(schema, &unlike),
                Ok(Vec::new()),
                "{schema} {unlike}"
            );
        }
    }
}

/// What `init` gives is judged by its own schema: its files are a list of texts.
///
/// Scenario: what `init` gives, with its files given as one text, is validated against the schema that it names.
///
/// Expected behavior:
/// - it does not pass.
#[test]
fn files_of_init_given_as_one_text_do_not_pass_its_schema() {
    let unlike = json!({"folder": "/srv/order-refunds", "files": "kinegraph.toml"});

    assert_ne!(
        complaints_of_named(WrittenProject::SCHEMA, &unlike),
        Ok(Vec::new())
    );
}

/// What `convert` gives is judged by its own schema: what a file is, is a word, a change says its word, and a thing that was left says where it stands.
///
/// Scenario: what `convert` gives of a document of this format, with what it is given as a number; and what it gives of a document of the old format, with a change that has no word, and with a thing that was left that has no line, are each validated against the schema that it names.
///
/// Expected behavior:
/// - none of them passes.
#[test]
fn a_result_of_convert_out_of_form_does_not_pass_its_schema() {
    let whole = serde_json::to_value(&converted()[0]).unwrap();
    let without = |pointer: &str, key: &str| {
        let mut unlike = whole.clone();
        let item = unlike.pointer_mut(pointer).unwrap();
        item.as_object_mut().unwrap().remove(key).unwrap();
        unlike
    };
    for unlike in [
        json!({"from": "/srv/refunds.workflow.json", "what": 1}),
        without("/changes/0", "change"),
        without("/left/0", "line"),
    ] {
        assert_ne!(
            complaints_of_named(Converted::SCHEMA, &unlike),
            Ok(Vec::new()),
            "{unlike}"
        );
    }
}

/// Returns what the three leaves of releases give, each by the name of its schema: a plan of an added and a retired workflow, the reply of its deployment and the deployment read back, each whole, then each cut to how many of its changes are of each `change`, the deployment's with its number.
fn released() -> Vec<(&'static str, Value)> {
    let workflow = |name: &str| WorkflowName::written(name).unwrap();
    let changes = vec![
        Change::Added {
            workflow: workflow("refunds"),
            revision: Digest::from_sha256([0xab; 32]),
        },
        Change::Retired {
            workflow: workflow("orders"),
        },
    ];
    let number = NonZeroU32::new(3).unwrap();
    let deployment = Deployment {
        number,
        made_by: "development".to_owned(),
        made_at: "2026-12-25T09:00:00Z".parse().unwrap(),
        prune: true,
        labels: Labels::default(),
        evidence: Some(json!({"passed": 1}).as_object().unwrap().clone()),
        changes: changes.clone(),
    };
    let counts = BTreeMap::from([("added".to_owned(), 1), ("retired".to_owned(), 1)]);
    let cut = |number| CutChanges {
        number,
        counts: counts.clone(),
    };
    vec![
        named(&PlanResult::Whole {
            changes: changes.clone(),
        }),
        named(&PlanResult::Cut(cut(None))),
        named(&DeployResult::Whole(DeployReply { number, changes })),
        named(&DeployResult::Cut(cut(Some(number)))),
        named(&DeploymentResult::Whole(Box::new(deployment))),
        named(&DeploymentResult::Cut(cut(Some(number)))),
    ]
}

/// Returns what `runs read` gives of two records cut to what fits a line: of a run that has ended, and of an update that holds no run.
fn cut_records() -> [ReadResult; 2] {
    let counts = BTreeMap::from([("firings".to_owned(), 2), ("tokens".to_owned(), 0)]);
    let ended = CutRun {
        run: serde_json::from_value(json!("0194b0a8-6c1e-7cc2-9b44-5a1f0f6b2e3d")).unwrap(),
        workflow: serde_json::from_value(json!("refunds")).unwrap(),
        revision: format!("sha256:{}", "0".repeat(64)).parse().unwrap(),
        status: "completed".to_owned(),
        started_at: "2026-12-25T09:00:00Z".parse().unwrap(),
        ended_at: Some("2026-12-25T09:01:00Z".parse().unwrap()),
    };
    [
        ReadResult::Cut(CutRecord {
            number: NonZeroU64::new(7).unwrap(),
            run: Some(ended),
            counts: counts.clone(),
        }),
        ReadResult::Cut(CutRecord {
            number: NonZeroU64::new(8).unwrap(),
            run: None,
            counts,
        }),
    ]
}

/// `check` never gives zero documents, and what it names says so: a folder that holds none of the files that it takes is refused as `no_file` (command line §5).
///
/// Scenario: `check`'s result of no document, and of one, is validated against what `check` names.
///
/// Expected behavior:
/// - the result of no document does not pass;
/// - the result of one passes.
#[test]
fn check_s_result_counts_one_document_at_least() {
    let complaints = [0, 1]
        .map(|documents| complaints_of_named(Checked::SCHEMA, &json!({ "documents": documents })));

    assert_ne!(complaints[0], Ok(Vec::new()));
    assert_eq!(complaints[1], Ok(Vec::new()));
}
