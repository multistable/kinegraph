// SPDX-License-Identifier: Apache-2.0
//! What the tree answers itself: the listing, the program's version, and what `describe` answers, each as its line (command line §5, §7).

use kinegraph_cli_runtime::{
    NotATree, Tree, carried, cut, describe, description_line, listing_line, version_line,
};
use output::{Described, Line, Program, written_bytes};
use serde_json::{Map, Value, json};

use crate::planted::{NAMES, RUNS, TREE, leaf};

/// The page whose example line the version's line is.
const CLI: &str = include_str!("../../../../../docs/spec/cli.md");

/// Returns `line` as it is printed, read back as JSON, and its exit class.
fn printed(line: &Line) -> (Value, u8) {
    (
        serde_json::from_str(&line.text().unwrap()).unwrap(),
        line.exit_class(),
    )
}

/// Returns the commands of the next actions of the printed line `line`.
fn commands(line: &Value) -> Vec<&str> {
    (line["next_actions"].as_array().unwrap().iter())
        .map(|action| action["command"].as_str().unwrap())
        .collect()
}

/// Returns the program's description that the tests hand `describe`.
fn program() -> Program {
    Program::of("1.2.3", "Apache-2.0")
}

/// Returns the line of what `describe` answers for `name`, or the line of its refusal, as it is printed.
fn described(name: Option<&str>) -> (Value, u8) {
    match describe(&NAMES, program(), name) {
        Ok(found) => printed(&description_line(&TREE, name, &found).unwrap()),
        Err(misread) => printed(&misread.line().unwrap()),
    }
}

/// The bare program lists the tree's first words in its groups, each with one sentence, and reads its first item next.
///
/// Scenario: the listing of no word is made of the planted tree, whose four groups hold `serve` and `migrate`; `describe`; `runs start` and `runs find`, under `runs`, which is no leaf's path; and `check`.
///
/// Expected behavior:
/// - its `command` is the program's name, its `args` `{}`, and it exits 0;
/// - its result holds the four groups, each with its first words, `runs` once with its own sentence and every other word with its leaf's description;
/// - its next actions describe `serve`, the first item, and then the program.
#[test]
fn the_bare_program_lists_the_first_words_in_the_groups_of_the_tree() {
    let (line, exit) = printed(&listing_line(&TREE, &[]).unwrap());

    assert_eq!(exit, 0);
    assert_eq!(
        (&line["command"], &line["args"]),
        (&json!("kinegraph"), &json!({}))
    );
    let word = |word: &str| json!({"word": word, "description": format!("Do what `{word}` does.")});
    assert_eq!(
        line["result"],
        json!({"groups": [
            {"first_words": [word("serve"), word("migrate")]},
            {"first_words": [word("describe")]},
            {"first_words": [{"word": RUNS.0, "description": RUNS.1}]},
            {"first_words": [word("check")]},
        ]})
    );
    assert_eq!(
        commands(&line),
        ["kinegraph describe serve", "kinegraph describe"]
    );
}

/// The first words of paths list the leaves under them, and read the first next.
///
/// Scenario: the listing of `runs` is made of the planted tree.
///
/// Expected behavior:
/// - its `command` is `kinegraph runs`, its `args` `{}`, and it exits 0;
/// - its result holds `runs start` and `runs find`, in the order of the tree, each with its description;
/// - its next actions describe `runs start`, then the program.
#[test]
fn the_first_words_of_paths_list_the_leaves_under_them() {
    let (line, exit) = printed(&listing_line(&TREE, &["runs".to_owned()]).unwrap());

    assert_eq!(exit, 0);
    assert_eq!(
        (&line["command"], &line["args"]),
        (&json!("kinegraph runs"), &json!({}))
    );
    let item = |path: &str| json!({"path": path, "description": format!("Do what `{path}` does.")});
    assert_eq!(
        line["result"],
        json!({"leaves": [item("runs start"), item("runs find")]})
    );
    assert_eq!(
        commands(&line),
        ["kinegraph describe runs start", "kinegraph describe"]
    );
}

/// The bare program of a tree whose first item is a first word that is no leaf's path reads that word's listing next.
///
/// Scenario: the listing of no word is made of a tree of two groups: `runs start` and `runs find`, under `runs`, which is no leaf's path; then `serve`.
///
/// Expected behavior:
/// - its next actions list the leaves under `runs`, the first item, as `kinegraph runs`, and then describe the program.
#[test]
fn a_first_item_that_is_no_leafs_path_is_listed_next() {
    let empty = json!({"type": "object", "properties": {}});
    let tree = Tree::new(
        vec![
            vec![
                leaf("runs start", "kinegraph runs start", &empty, &[]),
                leaf("runs find", "kinegraph runs find", &empty, &[]),
            ],
            vec![leaf("serve", "kinegraph serve", &empty, &[])],
        ],
        &[RUNS],
    )
    .unwrap();
    let (line, _) = printed(&listing_line(&tree, &[]).unwrap());

    assert_eq!(commands(&line), ["kinegraph runs", "kinegraph describe"]);
}

/// The version's line is the page's own example, byte for byte.
///
/// Scenario: the line of the version `0.1.0` is printed, and the page's example of `kinegraph --version` is taken from its first block.
///
/// Expected behavior:
/// - the two are the same bytes, and the line exits 0.
#[test]
fn the_versions_line_is_the_pages_example() {
    let example = CLI
        .lines()
        .find(|line| line.contains(r#""result":{"version":"#))
        .unwrap();

    let line = version_line("0.1.0").unwrap();

    assert_eq!(line.text().unwrap(), format!("{example}\n"));
    assert_eq!(line.exit_class(), 0);
}

/// `describe` answers the program's description, which it is handed, and the description of the leaf whose path it is given, with the next actions of each.
///
/// Scenario: `describe` is given no name, then the path `runs start`.
///
/// Expected behavior:
/// - each line's `command` is `kinegraph describe`, and each exits 0;
/// - the first holds `{}` as its `args`, the program under `program`, and next actions that describe each leaf in the order of the tree;
/// - the second holds the path as `name`, the leaf's description under `leaf`, and the next action that describes the program.
#[test]
fn describe_answers_the_program_and_each_leaf_by_its_path() {
    let (program_line, exit) = described(None);
    assert_eq!(exit, 0);
    assert_eq!(program_line["command"], "kinegraph describe");
    assert_eq!(program_line["args"], json!({}));
    assert_eq!(
        program_line["result"],
        serde_json::to_value(Described::Program { program: program() }).unwrap()
    );
    let paths = [
        "serve",
        "migrate",
        "describe",
        "runs start",
        "runs find",
        "check",
    ];
    let each: Vec<String> = paths
        .iter()
        .map(|path| format!("kinegraph describe {path}"))
        .collect();
    assert_eq!(commands(&program_line), each);

    let (leaf_line, exit) = described(Some("runs start"));
    assert_eq!(exit, 0);
    assert_eq!(leaf_line["command"], "kinegraph describe");
    assert_eq!(leaf_line["args"], json!({"name": "runs start"}));
    let leaf = TREE.leaf("runs start").unwrap().clone();
    assert_eq!(
        leaf_line["result"],
        serde_json::to_value(Described::Leaf {
            leaf: Box::new(leaf),
            senses: None
        })
        .unwrap()
    );
    assert_eq!(commands(&leaf_line), ["kinegraph describe"]);
}

/// A name of none of the six kinds is refused as `unknown_leaf`, which holds the name in `args` and opens with the listing of its words where they spell the first words of paths, or with the name nearest to it.
///
/// Scenario: `describe` is given `serv`; `runs`; `describ`; `zzzzz`, which is 5 from `serve`, from `check`, from the event `end` and from the word `fit`; `chec start`, whose second word counts its length against `check`; and a name of 200 letters.
///
/// Expected behavior:
/// - each is refused as `unknown_leaf`, its `command` `kinegraph describe`, its `words` and its `args`' `name` the name, and exits 2;
/// - `serv` is led by `kinegraph describe serve`, then `kinegraph describe describe` and `kinegraph describe`;
/// - `runs` is led by `kinegraph runs`, the listing of its words;
/// - `describ` is led by `kinegraph describe describe`, which is not given twice;
/// - `zzzzz` is led by `check`, a leaf's path, which comes before an event and a word, and the first leaf byte by byte, not `serve`, the first in the tree;
/// - `chec start` is led by `runs start`, which is 4 from it, and not by `check`, which is 1 and 5 from it;
/// - the name of 200 letters is carried as its first 128 and `…`, in `words` and in `args`.
#[test]
fn describe_refuses_a_name_that_is_no_leafs_path() {
    let next = |name: &str| {
        let (line, exit) = described(Some(name));
        assert_eq!(exit, 2, "{name}");
        assert_eq!(line["command"], "kinegraph describe", "{name}");
        assert_eq!(line["error"]["reason"], "unknown_leaf", "{name}");
        assert_eq!(
            line["args"]["name"], line["error"]["details"]["words"],
            "{name}"
        );
        commands(&line)
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<String>>()
    };

    assert_eq!(
        next("serv"),
        [
            "kinegraph describe serve",
            "kinegraph describe describe",
            "kinegraph describe"
        ]
    );
    assert_eq!(
        next("runs"),
        [
            "kinegraph runs",
            "kinegraph describe describe",
            "kinegraph describe"
        ]
    );
    assert_eq!(
        next("describ"),
        ["kinegraph describe describe", "kinegraph describe"]
    );
    assert_eq!(next("zzzzz")[0], "kinegraph describe check");
    assert_eq!(next("chec start")[0], "kinegraph describe runs start");
    let long = "a".repeat(200);
    let (line, _) = described(Some(&long));
    assert_eq!(
        line["args"],
        json!({"name": format!("{}…", "a".repeat(128))})
    );
    assert_eq!(line["error"]["details"]["words"], line["args"]["name"]);
}

/// A tree is made only where the listing can list it: no path given to two leaves, no path the first words of another, the leaves of each first word in one group, and each first word that is no leaf's path with its sentence.
///
/// Scenario: trees are made of `check` twice; of `serve` and `serve now`; of `runs start`, `check` and `runs find` in three groups; and of `runs start` alone with no sentence, then with the sentence of `runs`; and of `serve` alone with none.
///
/// Expected behavior:
/// - the first is refused as `TwoLeaves` of `check`, the second as `Opens` of `serve`, the third as `Parted` of `runs`, and the fourth as `Unsaid` of `runs`;
/// - the last two are made.
#[test]
fn a_tree_is_made_only_where_the_listing_can_list_it() {
    let empty = json!({"type": "object", "properties": {}});
    let of = |path: &str| leaf(path, &format!("kinegraph {path}"), &empty, &[]);
    let start = || vec![vec![of("runs start")]];

    for (groups, refused) in [
        (
            vec![vec![of("check"), of("check")]],
            NotATree::TwoLeaves("check".to_owned()),
        ),
        (
            vec![vec![of("serve"), of("serve now")]],
            NotATree::Opens("serve".to_owned()),
        ),
        (
            vec![
                vec![of("runs start")],
                vec![of("check")],
                vec![of("runs find")],
            ],
            NotATree::Parted("runs".to_owned()),
        ),
    ] {
        assert_eq!(
            Tree::new(groups, &[RUNS]).err(),
            Some(refused.clone()),
            "{refused}"
        );
    }
    assert_eq!(
        Tree::new(start(), &[]).unwrap_err(),
        NotATree::Unsaid("runs".to_owned())
    );
    assert!(Tree::new(start(), &[RUNS]).is_ok());
    assert!(Tree::new(vec![vec![of("serve")]], &[]).is_ok());
}

/// A leaf's arguments are carried with each text no longer than its first 128 characters, within a list or an object too, and every other value as it is.
///
/// Scenario: arguments with a text of 200 letters, a list of one such text and one short, an object whose one member is such a text, a switch, and a short text are carried.
///
/// Expected behavior:
/// - each long text is its first 128 letters and `…`, and every other value is as it was given.
#[test]
fn a_leafs_arguments_are_carried_no_longer_than_128_characters() {
    let long = "a".repeat(200);
    let cut = format!("{}…", "a".repeat(128));
    let args: Map<String, Value> =
        json!({"text": long, "list": [long, "b"], "labels": {"lead": long}, "wait": true, "short": "c"})
            .as_object()
            .cloned()
            .unwrap();

    assert_eq!(
        Value::Object(carried(&args)),
        json!({"text": cut, "list": [cut, "b"], "labels": {"lead": cut}, "wait": true, "short": "c"})
    );
}

/// Returns `args`, written as JSON, as arguments by name.
fn args_of(args: &Value) -> Map<String, Value> {
    args.as_object().cloned().unwrap()
}

/// A list in `args` is carried whole where `args`, as the line writes it, is within 1,024 bytes (command line §10 item 3).
///
/// Scenario: arguments whose one member, `path`, is a list of nine texts of 100 letters each are carried: `args` takes 11 bytes, and each text 102 and its comma.
///
/// Expected behavior:
/// - the list is carried whole, and `args` takes 937 bytes as the line writes it.
#[test]
fn a_list_within_the_bound_of_args_is_carried_whole() {
    let path = vec!["p".repeat(100); 9];
    let args = args_of(&json!({ "path": path }));

    let carried = carried(&args);

    assert_eq!(Value::Object(carried.clone()), json!({ "path": path }));
    assert_eq!(written_bytes(&carried), Ok(937));
}

/// A list that would take `args` past 1,024 bytes holds its first items, as many as keep `args` within them with the item `…` that ends it, and where no item fits, the item `…` alone (command line §10 item 3).
///
/// Scenario: arguments whose one member, `path`, is a list of ten texts of 100 letters each are carried, 1,040 bytes whole; then that list beside two texts of 128 characters each written as an escape of six bytes, which leave it no room.
///
/// Expected behavior:
/// - the list holds its first nine texts and `…`, 943 bytes, since ten would take 1,046;
/// - beside the two texts, the list holds `…` alone, and the texts are as they were.
#[test]
fn a_list_past_the_bound_of_args_holds_its_first_items_and_the_item_that_says_it_was_cut() {
    let path = vec!["p".repeat(100); 10];
    let wide = "\u{2028}".repeat(128);
    let crowded = args_of(&json!({ "a": wide, "b": wide, "path": path }));

    let cut = carried(&args_of(&json!({ "path": path })));
    let alone = carried(&crowded);

    let mut kept: Vec<Value> = path[..9].iter().map(|text| json!(text)).collect();
    kept.push(json!("…"));
    assert_eq!(Value::Object(cut.clone()), json!({ "path": kept }));
    assert_eq!(written_bytes(&cut), Ok(943));
    assert_eq!(
        Value::Object(alone),
        json!({ "a": wide, "b": wide, "path": ["…"] })
    );
}

/// A list of `args` is fitted by the bytes that the line writes, each character that it escapes counted as its escape (command line §10 items 2 and 3).
///
/// Scenario: arguments whose one member, `path`, is a list of twelve texts of 20 characters U+2028 each are carried: each text takes 62 bytes as JSON and 122 as the line writes it, escaped.
///
/// Expected behavior:
/// - the list holds its first eight texts and `…`, 1,000 bytes as the line writes them, where the twelve would take 766 as JSON alone.
#[test]
fn a_list_of_args_is_fitted_by_the_bytes_that_the_line_writes() {
    let path = vec!["\u{2028}".repeat(20); 12];
    let args = args_of(&json!({ "path": path }));

    let carried = carried(&args);

    let mut kept: Vec<Value> = path[..8].iter().map(|text| json!(text)).collect();
    kept.push(json!("…"));
    assert_eq!(Value::Object(carried.clone()), json!({ "path": kept }));
    assert_eq!(written_bytes(&carried), Ok(1_000));
}

/// A text that the caller gave is cut to its first 128 characters, counted as characters and not as bytes, and one that was cut is followed by `…` (command line §10).
///
/// Scenario: a text of 128 letters, one of 129, and one of 200 characters each of two bytes are cut.
///
/// Expected behavior:
/// - the first is whole;
/// - the second is its first 128 letters and `…`;
/// - the third is its first 128 characters and `…`.
#[test]
fn a_text_that_the_caller_gave_is_cut_after_128_characters() {
    let (whole, over, wide) = ("a".repeat(128), "a".repeat(129), "é".repeat(200));

    assert_eq!(
        [cut(&whole), cut(&over), cut(&wide)],
        [
            whole.clone(),
            format!("{whole}…"),
            format!("{}…", "é".repeat(128))
        ]
    );
}
