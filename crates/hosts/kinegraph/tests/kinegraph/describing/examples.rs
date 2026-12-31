// SPDX-License-Identifier: Apache-2.0
//! That the examples of the tree are one walk, the first session's, each read as `/bin/sh` reads its words: each kind that an example names is the kind that `init refunds` writes, each folder or path that an example gives a leaf, `init`'s name among them, is the folder that it writes, or a file in it, and each example of `runs start` starts that folder's workflow, `refunds`, and gives `--event` of its own: as a file only as `@refunds/event.json`, the event file that `init refunds` writes, and as JSON text only as the event that that file holds, `{"name": "Ada"}`, compared as values; and that each template writes a positional argument whose member is a list as `<name>...`, and only one whose member is a list or a text.

use std::process::Command;

use serde_json::{Value, json};

use super::{commands, line};

/// The kind that `init refunds` writes, with its version.
const KIND: &str = "refunds.greet@1";

/// The folder that `init refunds` writes, and the name of its workflow.
const FOLDER: &str = "refunds";

/// The event file that `init refunds` writes, as `--event` names a file, from the folder in which `init` ran.
const EVENT: &str = "@refunds/event.json";

/// Returns the event that the event file of `init refunds` holds.
fn session_event() -> Value {
    json!({"name": "Ada"})
}

/// Returns the words that `/bin/sh` reads of `text`, as it reads the words of a command that it runs, with no pattern made into the names of files: each as the program would be given it.
fn shell_read(text: &str) -> Vec<String> {
    let script = format!("set -f\nfor word in {text}; do printf '%s\\0' \"$word\"; done\n");
    let ran = Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .env_clear()
        .output()
        .unwrap();
    assert!(ran.status.success(), "{text}");
    let words = String::from_utf8(ran.stdout).unwrap();
    words.split_terminator('\0').map(str::to_owned).collect()
}

/// Returns the names of the positional arguments of `template`, in their order, each with whether it is written `<name>...`, which takes every positional word left.
fn positional(template: &str) -> Vec<(&str, bool)> {
    let mut names = Vec::new();
    let mut words = (template.split(' '))
        .map(|word| word.trim_matches(['[', ']']))
        .peekable();
    while let Some(word) = words.next() {
        if word.starts_with("--") {
            let _value = words.next_if(|value| value.starts_with('<'));
        } else if let Some(name) = word.strip_prefix('<') {
            let rest = name.strip_suffix(">...");
            names.push((rest.unwrap_or(name.trim_end_matches('>')), rest.is_some()));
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

/// Every example of the tree is a step of the first session's walk: each kind that one names is the session's, each folder or path that one gives a leaf is the session's folder or a file in it, and each start of a run starts the session's workflow, with an event of its own: the session's event file where it names a file, and the event that the file holds where it gives JSON text.
///
/// Scenario: each leaf of the tree is described, as the next actions of the program's description name them, and each word of each of its examples after the leaf's path is read, as `/bin/sh` reads the words: a word after an option that takes a value is that option's value, and any other word that opens with no `--` is the leaf's next positional argument, as its template names them.
///
/// Expected behavior:
/// - each word that names a kind with its version, or that gives one after the `=` of `--kind`, names `refunds.greet@1`, and some example names one;
/// - each word given as `folder` or `path`, or as `init`'s `name`, which names its folder, is `refunds` or opens with `refunds/`, and some example gives one;
/// - each workflow that an example of `runs start` names is `refunds`;
/// - each example of `runs start` gives `--event` of its own;
/// - each `--event` of `runs start` that names a file, with `@`, is `@refunds/event.json`, and some example names it;
/// - each `--event` of `runs start` that is JSON text, as `/bin/sh` reads its word, reads as JSON and is the event that the event file holds, `{"name": "Ada"}`, compared as values, and some example gives one.
#[test]
fn every_example_is_a_step_of_the_first_session() {
    let (program, _) = line(&["describe"]);
    let (mut kinds, mut folders) = (Vec::new(), Vec::new());
    let (mut workflows, mut starts) = (Vec::new(), Vec::new());
    for described in commands(&program) {
        let path = described.strip_prefix("kinegraph describe ").unwrap();
        let (described, _) = line(&["describe", path]);
        let leaf = &described["result"]["leaf"];
        let names: Vec<&str> = (positional(leaf["template"].as_str().unwrap()).into_iter())
            .map(|(name, _)| name)
            .collect();
        for example in leaf["examples"].as_array().unwrap() {
            let example = example.as_str().unwrap();
            let read = shell_read(example.strip_prefix(&format!("kinegraph {path}")).unwrap());
            let mut words = read.iter().map(String::as_str);
            let (mut place, mut event) = (0, None);
            while let Some(word) = words.next() {
                kinds.extend(Some(word).filter(|word| is_kind(word)).map(str::to_owned));
                if let Some(option) = word.strip_prefix("--") {
                    let schema = &leaf["parameters"]["properties"][option.replace('-', "_")];
                    if schema["type"] != "boolean" {
                        let value = words.next().unwrap_or_default();
                        let of_a_type = value.rsplit_once('=').filter(|_| option == "kind");
                        let kind = of_a_type.map_or(value, |(_, kind)| kind);
                        kinds.extend(Some(kind).filter(|word| is_kind(word)).map(str::to_owned));
                        if option == "event" {
                            event = Some(value.to_owned());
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
            if path == "runs start" {
                starts.push((example.to_owned(), event));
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
    let given: Vec<(&String, &String)> = (starts.iter())
        .filter_map(|(example, event)| event.as_ref().map(|event| (example, event)))
        .collect();
    assert_eq!(given.len(), starts.len(), "{starts:?}");
    let (files, texts): (Vec<_>, Vec<_>) =
        given.iter().partition(|(_, event)| event.starts_with('@'));
    assert!(files.iter().any(|(_, event)| *event == EVENT), "{files:?}");
    let other: Vec<&String> = (files.iter())
        .map(|(_, event)| *event)
        .filter(|event| *event != EVENT)
        .collect();
    assert_eq!(other, Vec::<&String>::new());
    assert_ne!(texts, Vec::new());
    for (example, event) in texts {
        let read: Option<Value> = serde_json::from_str(event).ok();
        assert_eq!(read, Some(session_event()), "{example}");
    }
}

/// A positional argument whose member is a list is written `<name>...` in its leaf's template, and one written so has a member that is a list, or a text that its words are joined into (command line §7).
///
/// Scenario: each leaf of the tree is described, as the next actions of the program's description name them, and each positional argument of its template is laid beside the schema of its member in the leaf's `parameters`.
///
/// Expected behavior:
/// - no positional argument whose member's schema is an array is written `<name>`;
/// - each written `<name>...` has a member whose schema is an array or a text;
/// - some leaf has an argument written `<name>...`.
#[test]
fn a_positional_list_is_written_with_its_dots() {
    let (program, _) = line(&["describe"]);
    let (mut misread, mut rests) = (Vec::new(), 0);
    for described in commands(&program) {
        let path = described.strip_prefix("kinegraph describe ").unwrap();
        let (described, _) = line(&["describe", path]);
        let leaf = &described["result"]["leaf"];
        for (name, rest) in positional(leaf["template"].as_str().unwrap()) {
            let member = leaf["parameters"]["properties"][name.replace('-', "_")]["type"].clone();
            let list = member == "array";
            rests += usize::from(rest);
            if list != rest && !(rest && member == "string") {
                misread.push(format!("<{name}> of `{path}`, of the type {member}"));
            }
        }
    }

    assert_eq!(misread, Vec::<String>::new());
    assert_ne!(rests, 0);
}
