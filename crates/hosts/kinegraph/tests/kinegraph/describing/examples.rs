// SPDX-License-Identifier: Apache-2.0
//! That the examples of the tree are one walk, the first session's: each kind that an example names is the kind that `init refunds` writes, each folder or path that an example gives a leaf, `init`'s name among them, is the folder that it writes, or a file in it, and each example of `runs start` starts that folder's workflow, `refunds`, with an event that the workflow takes, given as a file only as `@refunds/event.json`, the event file that `init refunds` writes.

use super::{commands, line};

/// The kind that `init refunds` writes, with its version.
const KIND: &str = "refunds.greet@1";

/// The folder that `init refunds` writes, and the name of its workflow.
const FOLDER: &str = "refunds";

/// The event file that `init refunds` writes, as `--event` names a file, from the folder in which `init` ran.
const EVENT: &str = "@refunds/event.json";

/// Returns the names of the positional arguments of `template`, in their order, the last with `...` where it takes every positional word left.
fn positional(template: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut words = (template.split(' '))
        .map(|word| word.trim_matches(['[', ']']))
        .peekable();
    while let Some(word) = words.next() {
        if word.starts_with("--") {
            let _value = words.next_if(|value| value.starts_with('<'));
        } else if let Some(name) = word.strip_prefix('<') {
            names.push(name.trim_end_matches('>').trim_end_matches(">..."));
        }
    }
    names
}

/// Returns whether `word` names a kind with its version: `<namespace>.<name>@<digits>`.
fn is_kind(word: &str) -> bool {
    word.split_once('@').is_some_and(|(kind, version)| {
        kind.contains('.')
            && !version.is_empty()
            && version.bytes().all(|byte| byte.is_ascii_digit())
    })
}

/// Every example of the tree is a step of the first session's walk: each kind that one names is the session's, each folder or path that one gives a leaf is the session's folder or a file in it, and each start of a run starts the session's workflow, with the session's event file where it names a file.
///
/// Scenario: each leaf of the tree is described, as the next actions of the program's description name them, and each word of each of its examples after the leaf's path is read: a word after an option that takes a value is that option's value, and any other word that opens with no `--` is the leaf's next positional argument, as its template names them.
///
/// Expected behavior:
/// - each word that names a kind with its version is `refunds.greet@1`, and some example names one;
/// - each word given as `folder` or `path`, or as `init`'s `name`, which names its folder, is `refunds` or opens with `refunds/`, and some example gives one;
/// - each workflow that an example of `runs start` names is `refunds`, and each of its examples gives `--event`;
/// - each `--event` of `runs start` that names a file, with `@`, is `@refunds/event.json`, and some example names it.
#[test]
fn every_example_is_a_step_of_the_first_session() {
    let (program, _) = line(&["describe"]);
    let (mut kinds, mut folders) = (Vec::new(), Vec::new());
    let (mut workflows, mut events) = (Vec::new(), Vec::new());
    for described in commands(&program) {
        let path = described.strip_prefix("kinegraph describe ").unwrap();
        let (described, _) = line(&["describe", path]);
        let leaf = &described["result"]["leaf"];
        let names = positional(leaf["template"].as_str().unwrap());
        for example in leaf["examples"].as_array().unwrap() {
            let example = example.as_str().unwrap();
            let mut words = example.split(' ').skip(1 + path.split(' ').count());
            let mut place = 0;
            while let Some(word) = words.next() {
                kinds.extend(Some(word).filter(|word| is_kind(word)).map(str::to_owned));
                if let Some(option) = word.strip_prefix("--") {
                    let schema = &leaf["parameters"]["properties"][option.replace('-', "_")];
                    if schema["type"] != "boolean" {
                        let value = words.next().unwrap_or_default();
                        kinds.extend(Some(value).filter(|word| is_kind(word)).map(str::to_owned));
                        if path == "runs start" && option == "event" {
                            events.push(format!("{value} in {example}"));
                        }
                    }
                    continue;
                }
                let name = names.get(place).or(names.last()).copied();
                place += 1;
                if path == "runs start" && name == Some("workflow") {
                    workflows.push(format!("{word} in {example}"));
                }
                let folder = ["folder", "path"]
                    .iter()
                    .chain((path == "init").then_some(&"name"));
                if name.is_some_and(|name| folder.clone().any(|given| *given == name)) {
                    folders.push(format!("{word} in {example}"));
                }
            }
        }
    }

    assert_ne!(kinds, Vec::<String>::new());
    assert!(kinds.iter().all(|kind| *kind == KIND), "{kinds:?}");
    assert_ne!(folders, Vec::<String>::new());
    let other: Vec<&String> = (folders.iter())
        .filter(|given| {
            !given.starts_with(&format!("{FOLDER} ")) && !given.starts_with(&format!("{FOLDER}/"))
        })
        .collect();
    assert_eq!(other, Vec::<&String>::new());
    assert_ne!(workflows, Vec::<String>::new());
    let other: Vec<&String> = (workflows.iter())
        .filter(|given| !given.starts_with(&format!("{FOLDER} ")))
        .collect();
    assert_eq!(other, Vec::<&String>::new());
    assert_eq!(events.len(), workflows.len(), "{events:?}");
    assert!(
        events
            .iter()
            .any(|given| given.starts_with(&format!("{EVENT} "))),
        "{events:?}"
    );
    let other: Vec<&String> = (events.iter())
        .filter(|given| given.starts_with('@') && !given.starts_with(&format!("{EVENT} ")))
        .collect();
    assert_eq!(other, Vec::<&String>::new());
}
