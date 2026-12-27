// SPDX-License-Identifier: Apache-2.0
//! What an invocation's words ask for, as command line §5 reads them: a leaf with its arguments, `--help`, the listing, or the version, with the switches that every leaf takes.

use std::ffi::OsString;

use kinegraph_cli_runtime::{Asked, Expected, Tree, read, read_judged};
use output::LeafDescription;
use serde_json::{Value, json};

use crate::planted::{held, leaf, words};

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
/// Scenario: `serve` is given its two options, one of them with `=`; `runs start` its positional argument, a list twice, a switch and an option with a hyphen, and then its switch twice; `describe` is given a name of two words, and nothing; and `check`, whose template writes a switch before its positional argument, is given both, and its positional argument alone.
///
/// Expected behavior:
/// - `serve` runs with `config` and `listen` as they were written;
/// - `runs start` runs with `workflow`, `label` as its two items, `wait` as `true` and `started_from` for `--started-from`, and, given `--wait` twice, with `wait` `true`;
/// - `describe runs start` runs with `name` `runs start`, and `describe` alone with no argument;
/// - `check --strict doc.json` runs with `strict` `true` and `document` `doc.json`, and `check doc.json` with `document` alone.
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
        run("runs start refunds --wait --wait").1,
        Ok(json!({"workflow": "refunds", "wait": true}))
    );
    assert_eq!(
        run("describe runs start").1,
        Ok(json!({"name": "runs start"}))
    );
    assert_eq!(run("describe").1, Ok(json!({})));
    assert_eq!(
        run("check --strict doc.json").1,
        Ok(json!({"strict": true, "document": "doc.json"}))
    );
    assert_eq!(run("check doc.json").1, Ok(json!({"document": "doc.json"})));
}

/// A positional argument that takes every word left gives them as a list of texts, one for each word as it was given, where its schema is an array, and as one text, the words one space apart, where it is not.
///
/// Scenario: in a tree of `paths [<path>...]`, whose `path` is a list of texts, and `names [<name>...]`, whose `name` is a text, each is given two words, the first of which holds a space; then nothing.
///
/// Expected behavior:
/// - `paths` runs with `path` the list of the two words, each whole;
/// - `names` runs with `name` the two words, one space apart;
/// - given nothing, each runs with no argument.
#[test]
fn every_word_left_is_a_list_where_the_schema_is_an_array() {
    let paths = leaf(
        "paths",
        "kinegraph paths [<path>...]",
        &json!({"type": "object", "properties": {"path": {"type": "array", "items": {"type": "string"}}}}),
        &[],
    );
    let names = leaf(
        "names",
        "kinegraph names [<name>...]",
        &json!({"type": "object", "properties": {"name": {"type": "string"}}}),
        &[],
    );
    let tree = Tree::new(vec![vec![paths, names]], &[]).unwrap();
    let args = |words: &[&str]| {
        let words: Vec<OsString> = words.iter().map(OsString::from).collect();
        let invocation = read(&tree, &words).unwrap();
        let Asked::Run { leaf: _, args } = invocation.asked() else {
            panic!("{words:?} runs no leaf");
        };
        Value::Object(args.clone().unwrap())
    };

    assert_eq!(
        args(&["paths", "my folder", "b.json"]),
        json!({"path": ["my folder", "b.json"]})
    );
    assert_eq!(
        args(&["names", "my folder", "b.json"]),
        json!({"name": "my folder b.json"})
    );
    assert_eq!(args(&["paths"]), json!({}));
    assert_eq!(args(&["names"]), json!({}));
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

/// An invocation says which of its leaf's options its words give, with `--help` too and where a value does not fit, so that a variable whose option is given is not read (command line §6).
///
/// Scenario: `serve` is given `--listen` and `--config`; `runs start` is given `--label` with `--help`, and `--started-from` with no value; `describe` is given its name; and the listing is asked for.
///
/// Expected behavior:
/// - `serve` gives `listen` and `config`, and not `mode`;
/// - `runs start` gives `label` with `--help`, and `started_from` though it is refused as `invalid_argument`, and neither gives `wait`;
/// - `describe`, whose name is positional, and the listing, give no option.
#[test]
fn an_invocation_says_which_options_of_its_leaf_it_gives() {
    let serve = words("serve --listen [::1]:5463 --config=a.toml").unwrap();
    assert!(serve.gives("listen") && serve.gives("config") && !serve.gives("mode"));
    let help = words("runs start refunds --label a --help").unwrap();
    assert!(matches!(help.asked(), Asked::Help(_)));
    assert!(help.gives("label") && !help.gives("wait"));
    let misfit = words("runs start refunds --started-from").unwrap();
    assert!(matches!(misfit.asked(), Asked::Run { args: Err(_), .. }));
    assert!(misfit.gives("started_from") && !misfit.gives("wait"));
    assert!(!words("describe serve").unwrap().gives("name"));
    assert!(!words("").unwrap().gives("listen"));
}

/// Words that name no leaf ask for the listing, the version or the program's description, and are no refusal.
///
/// Scenario: the program is given no word; `--verbose` alone; the first word `runs`; `runs` with `--human`; `--version`; `--help`; and `runs --help`.
///
/// Expected behavior:
/// - no word, and `--verbose`, ask for the listing of the first words, `--verbose` given;
/// - `runs`, with `--human` or without, asks for the listing of the leaves under `runs`;
/// - `--version` asks for the version;
/// - `--help` asks for the program's description, and `runs --help`, as `runs` alone does, for the listing of the leaves under `runs`.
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
    assert_eq!(
        asked("runs --help"),
        Asked::Listing(vec!["runs".to_owned()])
    );
}

/// A leaf's arguments that do not fit are refused as `invalid_argument`, the first in the order of the words, with what each was to be, once `--help` is not given.
///
/// Scenario: `serve` is given an option with no value, one option twice, and a positional word; `runs start` a switch with a value, and no positional argument; `runs start` both a switch with a value and an option with no value; `serve` a positional word and then an option with no value; and `migrate` an option with no value.
///
/// Expected behavior:
/// - each is refused as `invalid_argument`, held for the caller to ask for, with the option or the word that does not fit and what it was to be;
/// - the first of two that do not fit is the one refused, a positional word among them, so `serve here --listen` is refused for `here`;
/// - where every word fits, the argument that the leaf needs and was not given is the one refused;
/// - `migrate --config` is refused as `invalid_argument` too.
#[test]
fn arguments_that_do_not_fit_are_refused_in_the_order_of_the_words() {
    let argument = |line| {
        let misread = held(line);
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
    assert_eq!(
        argument("serve here --listen"),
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

/// A switch given a value is refused as `invalid_argument` wherever it stands: after a leaf's path, before it, and where no leaf is named; and it is not taken, while `--help`, given beside it, is still answered first.
///
/// Scenario: `--human=1` before `serve`'s path; `--help=1` after it; `--human=1` with the first word `runs`; `--help=1` and `--version=1` alone; and `runs --human=1 --help`.
///
/// Expected behavior:
/// - `--human=1 serve` holds `invalid_argument` of `--human`, "no value, since it is a switch", its next actions led by `serve`'s first example;
/// - `serve --help=1` holds the same of `--help`, which is not taken, so `serve` is not described;
/// - `runs --human=1` holds `invalid_argument` of `--human`, its `command` `kinegraph runs`, its next action the program's description alone;
/// - `--help=1` and `--version=1` hold it of `--help` and of `--version`;
/// - `runs --human=1 --help` asks for the listing of the leaves under `runs`.
#[test]
fn a_switch_given_a_value_is_refused_as_invalid_argument_wherever_it_stands() {
    let switch =
        |name: &str| json!({"argument": name, "expected": "no value, since it is a switch"});
    let details = |line| Value::Object(held(line).refusal().details());
    let next = |line| {
        (held(line).next_actions().iter())
            .map(|action| action.command.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        held("--human=1 serve").refusal().reason().name(),
        "invalid_argument"
    );
    assert_eq!(details("--human=1 serve"), switch("--human"));
    assert_eq!(
        next("--human=1 serve"),
        [
            "kinegraph serve --listen 127.0.0.1:5463",
            "kinegraph describe serve",
            "kinegraph describe"
        ]
    );
    assert_eq!(details("serve --help=1"), switch("--help"));
    assert_eq!(details("runs --human=1"), switch("--human"));
    assert_eq!(held("runs --human=1").command(), "kinegraph runs");
    assert_eq!(next("runs --human=1"), ["kinegraph describe"]);
    assert_eq!(details("--help=1"), switch("--help"));
    assert_eq!(details("--version=1"), switch("--version"));
    assert_eq!(
        words("runs --human=1 --help").unwrap().asked(),
        &Asked::Listing(vec!["runs".to_owned()])
    );
}

/// A word that opens with `--` is never an option's value: it is read as an option, and a value that opens with `--` is given after `=`.
///
/// Scenario: `serve`'s `--config` is followed by `--listen`, by `--help` and by `--bogus`; it is given `-`, a word of one hyphen, and `--listen` after `=`.
///
/// Expected behavior:
/// - `serve --config --listen` holds `invalid_argument` of `--config`, whose `expected` says that a value which opens with `--` is given after `=`;
/// - `serve --config --help` asks for the help of `serve`;
/// - `serve --config --bogus` is refused as `unknown_option` of `--bogus`;
/// - `serve --config -` runs with `config` `-`, and `serve --config=--listen` with `config` `--listen`.
#[test]
fn a_word_that_opens_with_two_hyphens_is_never_an_options_value() {
    assert_eq!(
        Value::Object(held("serve --config --listen").refusal().details()),
        json!({"argument": "--config", "expected": "a value; one that opens with `--` is given after `=`"})
    );
    assert_eq!(
        words("serve --config --help").unwrap().asked(),
        &Asked::Help(vec!["serve".to_owned()])
    );
    let misread = words("serve --config --bogus").unwrap_err();
    assert_eq!(misread.refusal().reason().name(), "unknown_option");
    assert_eq!(
        Value::Object(misread.refusal().details())["option"],
        "--bogus"
    );
    assert_eq!(run("serve --config -").1, Ok(json!({"config": "-"})));
    assert_eq!(
        run("serve --config=--listen").1,
        Ok(json!({"config": "--listen"}))
    );
}

/// Two options of which the leaf's description says, under `not`, that one excludes the other are refused at the second that is given, in the order of the words, as `invalid_argument` (command line §5, §7).
///
/// Scenario: in a tree of `make <name> [--python] [--rust]`, whose parameters name `python` and `rust` under `not`'s `required`, `make` is given each switch alone, then `--python --rust`, `--rust --python`, `--python --rust 1x`, whose name does not fit its form, and `1x --python --rust`; then `paths [--a] [--b]`, which names none under `not`, is given both.
///
/// Expected behavior:
/// - each switch alone runs, with the name and the switch;
/// - `--python --rust` names `--rust`, and `--rust --python` names `--python`, each "not given" since the other excludes it;
/// - `--python --rust 1x` names `--rust`, and `1x --python --rust` names `name`, the first word that does not fit;
/// - `paths --a --b` runs with both.
#[test]
fn an_option_that_one_given_before_it_excludes_is_refused_in_its_place() {
    let make = leaf(
        "make",
        "kinegraph make <name> [--python] [--rust]",
        &json!({
            "type": "object",
            "properties": {"name": {"type": "string"}, "python": {"type": "boolean"}, "rust": {"type": "boolean"}},
            "required": ["name"],
            "not": {"required": ["python", "rust"]},
        }),
        &[],
    );
    let paths = leaf(
        "paths",
        "kinegraph paths [--a] [--b]",
        &json!({"type": "object", "properties": {"a": {"type": "boolean"}, "b": {"type": "boolean"}}}),
        &[],
    );
    let tree = Tree::new(vec![vec![make, paths]], &[]).unwrap();
    let mut forms = |_: &LeafDescription, member: &str, value: &str| {
        if member == "name" && value.starts_with('1') {
            return Err(Expected("a name".to_owned()));
        }
        Ok(Value::String(value.to_owned()))
    };
    let mut asked = |line: &str| {
        let words: Vec<OsString> = line.split_whitespace().map(OsString::from).collect();
        let invocation = read_judged(&tree, &words, &mut forms).unwrap();
        let Asked::Run { leaf: _, args } = invocation.asked() else {
            panic!("{line} runs no leaf");
        };
        (args.clone().map(Value::Object)).map_err(|misread| {
            let details = misread.refusal().details();
            json!({"argument": details["argument"], "expected": details["expected"]})
        })
    };
    let refused = |argument: &str, other: &str| {
        Err(
            json!({"argument": argument, "expected": format!("not given, since `{other}` excludes it")}),
        )
    };

    assert_eq!(
        asked("make a --python"),
        Ok(json!({"name": "a", "python": true}))
    );
    assert_eq!(
        asked("make a --rust"),
        Ok(json!({"name": "a", "rust": true}))
    );
    assert_eq!(
        asked("make a --python --rust"),
        refused("--rust", "--python")
    );
    assert_eq!(
        asked("make a --rust --python"),
        refused("--python", "--rust")
    );
    assert_eq!(
        asked("make --python --rust 1x"),
        refused("--rust", "--python")
    );
    assert_eq!(
        asked("make 1x --python --rust"),
        Err(json!({"argument": "name", "expected": "a name"}))
    );
    assert_eq!(asked("paths --a --b"), Ok(json!({"a": true, "b": true})));
}
