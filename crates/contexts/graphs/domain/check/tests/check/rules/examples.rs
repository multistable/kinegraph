// SPDX-License-Identifier: Apache-2.0
//! Each rule's example against the check: what the example says that the check finds of what it is given is what the check finds.

use graphs::{Finding, Rule};
use kinegraph_check::{LockFile, check, check_lock_file, check_manifest, parse};
use serde_json::Value;

/// A finding as an example writes it: its rule's name, the file that it is of, and its place.
type Written = (String, String, String);

/// Returns each finding of `findings` as an example writes it, each of `of`.
fn written(findings: Vec<Finding>, of: &str) -> Vec<Written> {
    (findings.into_iter())
        .map(|finding| {
            let rule = finding.rule.name().to_owned();
            (rule, of.to_owned(), finding.at.as_str().to_owned())
        })
        .collect()
}

/// Returns every finding that the check makes of what `given` holds, as the example's `given` writes it, in the check's order: of a document, the findings of parsing it and its lock file, the empty one where none is given, else of checking it beside that lock file; of a lock file or a manifest alone, those of parsing it, else of checking it.
fn found(given: &Value) -> Vec<Written> {
    let text = |file: &str| given.get(file).and_then(Value::as_str);
    if let Some(document) = text("document") {
        let lock_file = text("lock_file").map_or_else(
            || Ok(LockFile::empty()),
            |lock_file| parse(lock_file, None).and_then(|parsed| check_lock_file(&parsed)),
        );
        return match (parse(document, None), lock_file) {
            (Ok(parsed), Ok(lock_file)) => written(
                check(&parsed, &lock_file).err().unwrap_or_default(),
                "document",
            ),
            (parsed, lock_file) => {
                let mut found = written(parsed.err().unwrap_or_default(), "document");
                found.extend(written(lock_file.err().unwrap_or_default(), "lock_file"));
                found
            }
        };
    }
    if let Some(lock_file) = text("lock_file") {
        let checked = parse(lock_file, None).and_then(|parsed| check_lock_file(&parsed));
        return written(checked.err().unwrap_or_default(), "lock_file");
    }
    let manifest = text("manifest").unwrap();
    let findings = match parse(manifest, None) {
        Ok(parsed) => check_manifest(&parsed)
            .err()
            .map(|refused| refused.findings),
        Err(findings) => Some(findings),
    };
    written(findings.unwrap_or_default(), "manifest")
}

/// Returns the findings that `example` says that the check makes, as it writes them.
fn said(example: &Value) -> Vec<Written> {
    let text = |finding: &Value, key: &str| finding[key].as_str().unwrap().to_owned();
    (example["found"].as_array().unwrap().iter())
        .map(|finding| {
            (
                text(finding, "rule"),
                text(finding, "of"),
                text(finding, "at"),
            )
        })
        .collect()
}

/// Every rule's example is what the check finds: the check makes exactly the findings that the example lists of what it is given, in their order, and the rule is among them.
///
/// Scenario: the files that each rule's example gives, each as its text, are checked: a document beside its lock file, or beside the empty one where none is given; a lock file alone; or a manifest alone.
///
/// Expected behavior:
/// - for each rule, the check's findings, each as its rule, the file that it is of and its place, are the example's `found`, in its order;
/// - the rule's own name is among them.
#[test]
fn every_rule_s_example_is_what_the_check_finds() {
    let differing: Vec<_> = (Rule::ALL.iter().copied())
        .filter_map(|rule| {
            let example: Value = serde_json::from_str(rule.example()).unwrap();
            let found = found(&example["given"]);
            let own = found.iter().any(|(named, _, _)| named == rule.name());
            (found != said(&example) || !own).then(|| (rule.name(), found))
        })
        .collect();

    assert_eq!(differing, Vec::<(&str, Vec<Written>)>::new());
}
