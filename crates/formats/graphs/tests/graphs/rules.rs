// SPDX-License-Identifier: Apache-2.0
//! The rules of the check's findings: each written by its own name, each with an example of the form that the list generated for every client holds, and the examples' files named by the rules alone.

use kinegraph_graphs::Rule;
use serde_json::{Map, Value};

/// Returns what is wrong with `example`, the example of `rule`, as its text stands, or none where it is of its form: an object of `given` and `found` alone; `given` holding the text of a `document`, with a `lock_file` beside it or not, or of a `lock_file` or a `manifest` alone; and `found` a list of one finding or more, each of `rule`, `of` and `at` alone, its rule a rule's name, its `of` a file that `given` holds and its `at` a JSON Pointer, the example's own rule among them.
fn wrong(rule: Rule, example: &str) -> Option<String> {
    let Ok(Value::Object(example)) = serde_json::from_str::<Value>(example) else {
        return Some("it is no object of JSON".to_owned());
    };
    let mut keys: Vec<_> = example.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys != ["found", "given"] {
        return Some(format!("it holds {keys:?}"));
    }
    let given = example.get("given").and_then(Value::as_object);
    let files: Option<Vec<_>> = given.map(|given| {
        let mut files: Vec<_> = given.keys().map(String::as_str).collect();
        files.sort_unstable();
        files
    });
    let taken = [
        vec!["document"],
        vec!["document", "lock_file"],
        vec!["lock_file"],
        vec!["manifest"],
    ];
    if !files.as_ref().is_some_and(|files| taken.contains(files)) {
        return Some(format!("its given holds {files:?}"));
    }
    if given.is_some_and(|given| given.values().any(|text| !text.is_string())) {
        return Some("a given file is not a text".to_owned());
    }
    let found = example.get("found").and_then(Value::as_array);
    let Some(found) = found.filter(|found| !found.is_empty()) else {
        return Some("its found is no list of one finding or more".to_owned());
    };
    let unformed = found
        .iter()
        .find(|finding| !formed(finding.as_object(), given));
    if let Some(finding) = unformed {
        return Some(format!("{finding} is not a finding of what is given"));
    }
    let own = found.iter().any(|finding| finding["rule"] == rule.name());
    (!own).then(|| "its own rule is not among what is found".to_owned())
}

/// Returns whether `finding` is an object of `rule`, a rule's name, `of`, a file that `given` holds, and `at`, a JSON Pointer, and of nothing else.
fn formed(finding: Option<&Map<String, Value>>, given: Option<&Map<String, Value>>) -> bool {
    let Some(finding) = finding else {
        return false;
    };
    let mut keys: Vec<_> = finding.keys().map(String::as_str).collect();
    keys.sort_unstable();
    let named = (finding.get("rule").and_then(Value::as_str)).and_then(Rule::named);
    let of = (finding.get("of").and_then(Value::as_str))
        .is_some_and(|of| given.is_some_and(|given| given.contains_key(of)));
    let at = (finding.get("at").and_then(Value::as_str))
        .is_some_and(|at| at.is_empty() || at.starts_with('/'));
    keys == ["at", "of", "rule"] && named.is_some() && of && at
}

/// Every rule is written by its own name, one that no other rule has, and read back from it.
///
/// Scenario: each rule of `Rule::ALL` is written as JSON, and its name read back.
///
/// Expected behavior:
/// - there are thirty-three rules, and no name stands twice;
/// - each is written as the text of its name, which is lower-case words joined by `_`;
/// - each name reads back as its rule, and a name that no rule has reads as none.
#[test]
fn every_rule_is_written_by_its_own_name() {
    let names: Vec<_> = Rule::ALL.iter().copied().map(Rule::name).collect();
    let mut distinct = names.clone();
    distinct.sort_unstable();
    distinct.dedup();

    assert_eq!((names.len(), distinct.len()), (33, 33));
    for &rule in Rule::ALL {
        let written = serde_json::to_value(rule).ok();
        assert_eq!(written, Some(Value::from(rule.name())));
        assert!(
            (rule.name().split('_'))
                .all(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase())),
            "{}",
            rule.name()
        );
        assert_eq!(Rule::named(rule.name()), Some(rule));
    }
    assert_eq!(Rule::named("not-json"), None);
}

/// Every rule has an example of the form that the generated list holds, in which the check finds the rule.
///
/// Scenario: the example of each rule of `Rule::ALL` is read as JSON.
///
/// Expected behavior:
/// - each is an object of `given` and `found` alone;
/// - its `given` holds the text of a document, with a lock file beside it or not, or of a lock file or a manifest alone;
/// - its `found` is a list of one finding or more, each of `rule`, `of` and `at` alone: a rule's name, a file that `given` holds, and a JSON Pointer;
/// - the rule's own name is among what is found.
#[test]
fn every_rule_has_an_example_of_its_form() {
    let wrong: Vec<_> = (Rule::ALL.iter().copied())
        .filter_map(|rule| wrong(rule, rule.example()).map(|why| (rule.name(), why)))
        .collect();

    assert_eq!(wrong, Vec::<(&str, String)>::new());
}

/// Every rule has a title and a fix of one sentence each, and its fix does not repeat its title.
///
/// Scenario: the title and the fix of each rule of `Rule::ALL` are read.
///
/// Expected behavior:
/// - each opens with a capital letter and ends with a full stop;
/// - no two rules share a title, and no fix is its rule's title.
#[test]
fn every_rule_has_a_title_and_a_fix_of_its_own() {
    let mut titles: Vec<_> = Rule::ALL.iter().copied().map(Rule::title).collect();
    titles.sort_unstable();
    titles.dedup();

    assert_eq!(titles.len(), Rule::ALL.len());
    for &rule in Rule::ALL {
        for sentence in [rule.title(), rule.fix()] {
            let capital = sentence.chars().next().is_some_and(char::is_uppercase);
            assert!(capital && sentence.ends_with('.'), "{sentence}");
        }
        assert_ne!(rule.title(), rule.fix());
    }
}

/// The examples' files are exactly the rules': one for each rule, named by it, and none of a name that no rule has.
///
/// Scenario: the names of the files of `rules/` in this crate are read beside the names of the rules of `Rule::ALL`, each with `.json` after it.
///
/// Expected behavior:
/// - the two lists, each in its order as text, are the same.
#[test]
fn the_examples_files_are_named_by_the_rules_and_by_nothing_else() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/rules");
    let mut files: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort_unstable();
    let mut names: Vec<String> = Rule::ALL
        .iter()
        .map(|rule| format!("{}.json", rule.name()))
        .collect();
    names.sort_unstable();

    assert_eq!(files, names);
}
