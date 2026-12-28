// SPDX-License-Identifier: Apache-2.0
//! That the examples of the tree are one walk, the first session's: each kind that an example names is the kind that `init refunds` writes, and each folder or path that an example gives a leaf, `init`'s name among them, is the folder that it writes, or a file in it.

use super::{commands, line};

/// The kind that `init refunds` writes, with its version.
const KIND: &str = "refunds.greet@1";

/// The folder that `init refunds` writes.
const FOLDER: &str = "refunds";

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

/// Every example of the tree is a step of the first session's walk: each kind that one names is the session's, and each folder or path that one gives a leaf is the session's folder or a file in it.
///
/// Scenario: each leaf of the tree is described, as the next actions of the program's description name them, and each word of each of its examples after the leaf's path is read: a word after an option that takes a value is that option's value, and any other word that opens with no `--` is the leaf's next positional argument, as its template names them.
///
/// Expected behavior:
/// - each word that names a kind with its version is `refunds.greet@1`, and some example names one;
/// - each word given as `folder` or `path`, or as `init`'s `name`, which names its folder, is `refunds` or opens with `refunds/`, and some example gives one.
#[test]
fn every_example_is_a_step_of_the_first_session() {
    let (program, _) = line(&["describe"]);
    let (mut kinds, mut folders) = (Vec::new(), Vec::new());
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
                        kinds.extend(words.next().filter(|word| is_kind(word)).map(str::to_owned));
                    }
                    continue;
                }
                let name = names.get(place).or(names.last()).copied();
                place += 1;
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
}
