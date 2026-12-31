// SPDX-License-Identifier: Apache-2.0
//! The laws G1 and G2 of converting §7, over generated files of the old format: that nothing of the old file goes unsaid, and that the same invocation gives the same new file and the same result.

use std::fs;

use cli_graphs::NodeWork;
use proptest::prelude::Strategy;
use proptest::test_runner::{TestCaseError, TestRunner};
use proptest::{prop_assert_eq, prop_oneof};
use serde_json::{Value, json};

use crate::aids::{LOCK, beside, converted, current, new_of};
use crate::generated::document::documents;
use crate::generated::nodes::{NAMED, NAMED_KIND};
use crate::generated::scenario::{DOCUMENT, Of, scenarios};
use crate::generated::{Part, marked, marked_said};
use crate::shared::folder;

/// The nodes of the document that the generated scenarios are converted beside: two triggers, a refund and a second one, each an effect, and a wait.
const NODES: [Of; 5] = [
    ("start", NodeWork::Trigger { maps: false }),
    ("again", NodeWork::Trigger { maps: false }),
    ("refund", NodeWork::Effect),
    ("second", NodeWork::Effect),
    ("pause", NodeWork::Own),
];

/// Returns the document of [`NODES`], which the check passes beside the lock file of the tests.
fn document() -> String {
    current(
        r#",{"id":"again","kind":"on_start@1"},{"id":"refund","kind":"shop.refund@1","join":"any_success","with":{"order_id":"o1"}},{"id":"second","kind":"shop.refund@1","with":{"order_id":"o2"}},{"id":"pause","kind":"wait@1","with":{"duration_seconds":60}}"#,
        r#"{"from":"start","to":"refund"},{"from":"again","to":"refund"},{"from":"refund","to":"second"},{"from":"second","to":"pause"}"#,
    )
}

/// Returns the options with which a generated document is converted: a kind for the type to which the page gives none.
fn naming() -> Value {
    json!({"kind": [format!("{NAMED}={NAMED_KIND}")]})
}

/// Holds that what `convert` makes of `part`, a whole file, in the folder `at` with `more`, is what its rows say: the new file, and all that is said of the old one.
fn holds(part: &Part, at: &std::path::Path, more: &Value) -> Result<(), TestCaseError> {
    let new = new_of(&part.old.to_string(), at, more);
    let said = marked_said([new.changes(), new.left()].concat(), &part.said);
    let file = (part.new.as_ref()).map(|expected| marked(new.file, expected));
    prop_assert_eq!(&file, &part.new);
    let expected = part
        .said
        .iter()
        .map(|(word, place)| ((*word).to_owned(), place.clone()));
    let mut expected: Vec<(String, String)> = expected.collect();
    expected.sort();
    prop_assert_eq!(said, expected);
    Ok(())
}

/// G1 of a document: each of its fields stands in the new file as its row says, goes without a word where its row says so, or is named in the result.
///
/// Scenario: 256 generated documents of the old format are each converted: a trigger of any type and up to four nodes, each of any type that a row names or of one that none does; edges and message edges between them; each field that a row names, left out, stated as `null` and in each form that the row gives; guards, reads, templates and texts of any form that open as a read or a template does; and in each object a field that no row names.
///
/// Expected behavior:
/// - the new file is what the rows make of the old one, field by field, and holds nothing more;
/// - the result names each part that goes with a word, that may mean something else or that is left, at its place, and no other: a part of the old file that is missing from both would be one that goes unsaid;
/// - of a text of any form that opens as a read or a template does, the result names the place.
#[test]
fn nothing_of_an_old_document_goes_unsaid() {
    let at = folder("g1d");
    TestRunner::default()
        .run(&documents(), |document| holds(&document, &at, &naming()))
        .unwrap();
}

/// G1 of a scenario: each of its fields stands in the new file as its row says, goes without a word where its row says so, or is named in the result, and so is each node of its document that it gives no stub and that is answered otherwise.
///
/// Scenario: 256 generated scenarios of the old format are each converted beside a document of two triggers, two effects and a wait: each field that a row names, left out, stated as `null` and in each form that the row gives; a stub of each node or none; under each `on_unstubbed`; and in each object a field that no row names.
///
/// Expected behavior:
/// - the new file is what the rows make of the old one, field by field, and holds nothing more;
/// - the result names each part that goes with a word, that may mean something else or that is left, at its place, and each node that is answered otherwise, and no other.
#[test]
fn nothing_of_an_old_scenario_goes_unsaid() {
    let at = folder("g1s");
    fs::write(at.join(DOCUMENT), document()).unwrap();
    fs::write(at.join("kinds.lock.json"), LOCK).unwrap();
    let beside = json!({"document": DOCUMENT});
    TestRunner::default()
        .run(&scenarios(&NODES), |scenario| {
            holds(&scenario, &at, &beside)
        })
        .unwrap();
}

/// G2, the same invocation gives the same: over the same files, with nothing at the new file's path, it writes the same new file, byte for byte, and gives the same result.
///
/// Scenario: 256 generated files of the old format, documents and scenarios, are each converted twice by one invocation, the new file taken away between.
///
/// Expected behavior:
/// - the two new files are the same bytes, and the two results are equal, with the lists, the counts and the old lines.
#[test]
fn the_same_invocation_gives_the_same_file_and_the_same_result() {
    let at = folder("g2");
    let _option = beside(&at, ["", ""]);
    fs::write(at.join(DOCUMENT), document()).unwrap();
    let args = json!({"file": "old.json", "out": "out.json", "dir": "new"});
    let with = |more: Value| {
        let mut args = args.clone();
        args.as_object_mut()
            .unwrap()
            .extend(more.as_object().cloned().unwrap());
        args
    };
    let of_document = with(naming());
    let of_scenario = with(json!({"document": DOCUMENT}));
    let files = prop_oneof![
        documents().prop_map(move |part| (part.old, of_document.clone())),
        scenarios(&NODES).prop_map(move |part| (part.old, of_scenario.clone())),
    ];
    TestRunner::default()
        .run(&files, |(old, args)| {
            fs::write(at.join("old.json"), old.to_string()).unwrap();
            let once = || {
                let gave = converted(&args, &at).unwrap();
                let entry = fs::read_dir(at.join("new"))
                    .unwrap()
                    .next()
                    .unwrap()
                    .unwrap();
                let bytes = fs::read(entry.path()).unwrap();
                fs::remove_file(entry.path()).unwrap();
                (gave, bytes)
            };
            prop_assert_eq!(once(), once());
            Ok(())
        })
        .unwrap();
}
