// SPDX-License-Identifier: Apache-2.0
//! What an invocation's words ask for, as command line §5 reads them: a leaf with its arguments, `--help`, the listing, or the version, with the switches that every leaf takes.

use kinegraph_cli_runtime::Asked;
use serde_json::{Value, json};

use crate::planted::words;

/// Returns the path of the leaf that `line` runs, and its arguments, or the reason that refuses them.
fn run(line: &str) -> (String, Result<Value, String>) {
    let invocation = words(line).unwrap();
    let Asked::Run { leaf, args } = invocation.asked() else {
        panic!("{line} runs no leaf: {:?}", invocation.asked());
    };
    let args = (args.clone())
        .map(Value::Object)
        .map_err(|misread| misread.refusal().reason().name().to_owned());
    (leaf.leaf().path.clone(), args)
}

/// A leaf's words become its arguments by their members' names: a value as the next word or after `=`, a switch as `true`, a list's items in their order, and positional words in the order of the template.
///
/// Scenario: `serve` is given its two options, one of them with `=`; `runs start` its positional argument, a list twice, a switch and an option with a hyphen; `describe` is given a name of two words, and nothing; and a value that opens with `--` is given as the next word.
///
/// Expected behavior:
/// - `serve` runs with `config` and `listen` as they were written;
/// - `runs start` runs with `workflow`, `label` as its two items, `wait` as `true` and `started_from` for `--started-from`;
/// - `describe runs start` runs with `name` `runs start`, and `describe` alone with no argument;
/// - `serve --config --listen` runs with `config` `--listen`, the next word, whatever it holds.
#[test]
fn a_leafs_words_become_its_arguments_by_name() {
    assert_eq!(
        run("serve --config=./settings.toml --listen [::1]:5463"),
        (
            "serve".to_owned(),
            Ok(json!({"config": "./settings.toml", "listen": "[::1]:5463"}))
        ),
    );
    assert_eq!(
        run("runs start refunds --label a --wait --label b --started-from 2026-12-24T00:00:00Z").1,
        Ok(
            json!({"label": ["a", "b"], "wait": true, "started_from": "2026-12-24T00:00:00Z", "workflow": "refunds"})
        ),
    );
    assert_eq!(
        run("describe runs start").1,
        Ok(json!({"name": "runs start"}))
    );
    assert_eq!(run("describe").1, Ok(json!({})));
    assert_eq!(
        run("serve --config --listen").1,
        Ok(json!({"config": "--listen"}))
    );
}

/// `--human`, `--help` and `--verbose` stand before a leaf's path or after it, and `--help` is answered in place of the leaf, whatever its arguments are.
///
/// Scenario: `serve` is given `--human` before its path and `--verbose` after it; `runs start` is given `--help` with a positional word too many; and `--help` is given before `migrate`'s path.
///
/// Expected behavior:
/// - `serve` runs, with `human` and `verbose` given;
/// - `runs start` is asked for its help, by the words of its path, and its arguments are not judged;
/// - `migrate` is asked for its help too.
#[test]
fn the_switches_of_every_leaf_stand_before_its_path_or_after_it() {
    let invocation = words("--human serve --verbose").unwrap();
    assert!(
        matches!(invocation.asked(), Asked::Run { leaf, args: Ok(_) } if leaf.leaf().path == "serve")
    );
    assert!(invocation.human() && invocation.verbose());
    let help = |line| words(line).unwrap().asked().clone();
    assert_eq!(
        help("runs start refunds more --help"),
        Asked::Help(vec!["runs".to_owned(), "start".to_owned()])
    );
    assert_eq!(
        help("--help migrate"),
        Asked::Help(vec!["migrate".to_owned()])
    );
}

/// Words that name no leaf ask for the listing, the version or the program's description, and are no refusal.
///
/// Scenario: the program is given no word; `--verbose` alone; the first word `runs`; `runs` with `--human`; `--version`; `--help`; and `runs --help`.
///
/// Expected behavior:
/// - no word, and `--verbose`, ask for the listing of the first words, `--verbose` given;
/// - `runs`, with `--human` or without, asks for the listing of the leaves under `runs`;
/// - `--version` asks for the version;
/// - `--help` asks for the program's description, and `runs --help` for that of `runs`.
#[test]
fn words_that_name_no_leaf_ask_for_the_listing_the_version_or_the_description() {
    let asked = |line| words(line).unwrap().asked().clone();
    assert_eq!(asked(""), Asked::Listing(Vec::new()));
    assert_eq!(asked("--verbose"), Asked::Listing(Vec::new()));
    assert!(words("--verbose").unwrap().verbose());
    assert_eq!(asked("runs"), Asked::Listing(vec!["runs".to_owned()]));
    assert_eq!(
        asked("--human runs"),
        Asked::Listing(vec!["runs".to_owned()])
    );
    assert_eq!(asked("--version"), Asked::Version);
    assert_eq!(asked("--help"), Asked::Help(Vec::new()));
    assert_eq!(asked("runs --help"), Asked::Help(vec!["runs".to_owned()]));
}

/// A leaf's arguments that do not fit are refused as `invalid_argument`, the first in the order of the words, with what each was to be, once `--help` is not given.
///
/// Scenario: `serve` is given an option with no value, one option twice, and a positional word; `runs start` a switch with a value, and no positional argument; and `runs start` both a switch with a value and an option with no value.
///
/// Expected behavior:
/// - each is refused as `invalid_argument`, held for the caller to ask for, with the option or the word that does not fit and what it was to be;
/// - the first of two that do not fit is the one refused.
#[test]
fn arguments_that_do_not_fit_are_refused_in_the_order_of_the_words() {
    let argument = |line| {
        let invocation = words(line).unwrap();
        let Asked::Run {
            leaf: _,
            args: Err(misread),
        } = invocation.asked()
        else {
            panic!("{line} is not refused");
        };
        assert_eq!(
            misread.refusal().reason().name(),
            "invalid_argument",
            "{line}"
        );
        let details = Value::Object(misread.refusal().details());
        (details["argument"].clone(), details["expected"].clone())
    };
    let value = json!("a value: the word after it, or what follows `=`");
    assert_eq!(
        argument("serve --listen"),
        (json!("--listen"), value.clone())
    );
    assert_eq!(
        argument("serve --listen a --listen b"),
        (
            json!("--listen"),
            json!("given once, since it takes one value")
        )
    );
    assert_eq!(
        argument("serve here"),
        (
            json!("here"),
            json!("no word, since the leaf takes no positional argument more")
        )
    );
    let switch = json!("no value, since it is a switch");
    assert_eq!(
        argument("runs start refunds --wait=yes"),
        (json!("--wait"), switch.clone())
    );
    assert_eq!(
        argument("runs start --human"),
        (json!("workflow"), json!("given, since the leaf needs it"))
    );
    assert_eq!(
        argument("runs start refunds --human=yes --label"),
        (json!("--human"), switch)
    );
    assert_eq!(
        run("migrate --config").1,
        Err("invalid_argument".to_owned())
    );
}
