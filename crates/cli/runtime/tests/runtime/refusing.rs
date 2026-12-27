// SPDX-License-Identifier: Apache-2.0
//! Why an invocation's words are refused, in command line §5's order, with the details and the next actions of each reason, and a text that the caller gave carried no longer than 128 characters.

use std::ffi::OsString;

use kinegraph_cli_runtime::{Asked, Lists, Names, Tree, describe, read, variable_line};
use output::{InvalidVariable, Program, ProgramRefusal};
use serde_json::{Value, json};

use crate::planted::{TREE, held, leaf, next, read_os, refused, words};

/// A word that is not text is refused as `invalid_word`, before any other reason, with its number among the words.
///
/// Scenario: an unknown option, then a word whose bytes are not UTF-8.
///
/// Expected behavior:
/// - the words are refused as `invalid_word`, at index 2, and not as `unknown_option`.
#[cfg(unix)]
#[test]
fn a_word_that_is_not_text_is_refused_before_all_else() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt as _;

    let not_text = [OsString::from("--bogus"), OsString::from_vec(vec![0xff])];
    let misread = read_os(&not_text).unwrap_err();
    assert_eq!(misread.refusal().reason().name(), "invalid_word");
    assert_eq!(
        Value::Object(misread.refusal().details()),
        json!({"index": 2})
    );
}

/// After `invalid_word`, the words are refused for the first that holds of `unknown_leaf` and `unknown_option`; `--help` is answered after them, and `invalid_argument` is judged after `--help`.
///
/// Scenario: words that hold two reasons each, the one later in the page's order standing first among the words: an unknown option before words that name no leaf; an argument that does not fit before an option that `runs start` lacks; and an argument that does not fit beside `--help`.
///
/// Expected behavior:
/// - the first is `unknown_leaf`;
/// - the second is `unknown_option`, of the option that the leaf lacks;
/// - the third is answered as `--help` of `runs start`.
#[test]
fn the_words_are_refused_in_the_pages_order() {
    assert_eq!(refused("--bogus chek").0, "unknown_leaf");
    let (reason, details) = refused("runs start refunds --wait=yes --wiat");
    assert_eq!(
        (reason.as_str(), &details["option"]),
        ("unknown_option", &json!("--wiat"))
    );
    assert_eq!(
        words("runs start refunds --wait=yes --help")
            .unwrap()
            .asked(),
        &Asked::Help(vec!["runs".to_owned(), "start".to_owned()]),
    );
}

/// `unknown_leaf` holds the words that were read as a path, and its next actions open with the path or the first word nearest to them, measured word for word, then describe the program.
///
/// Scenario: words that name no leaf: one slip from `serve`; one slip from `migrate`; one slip from the first word `runs`, which is no leaf's path; and `runs` with a slip from `start`, which the first word `runs` is nearer to, being measured on its one word.
///
/// Expected behavior:
/// - `serv` is led by `kinegraph describe serve`, and holds `words` `serv`;
/// - `migrat` is led by `kinegraph describe migrate`;
/// - `rns` and `runs strat` are led by `kinegraph runs`, and `runs strat` holds `words` `runs strat` with `--human` among the words;
/// - each list ends with `kinegraph describe`, and the line's `command` is the program's name and the words.
#[test]
fn an_unknown_leaf_is_led_by_the_nearest_path_or_first_word() {
    assert_eq!(
        next("serv"),
        ["kinegraph describe serve", "kinegraph describe"]
    );
    assert_eq!(refused("serv").1, json!({"words": "serv"}));
    assert_eq!(
        next("migrat"),
        ["kinegraph describe migrate", "kinegraph describe"]
    );
    assert_eq!(next("rns"), ["kinegraph runs", "kinegraph describe"]);
    assert_eq!(next("runs strat"), ["kinegraph runs", "kinegraph describe"]);
    assert_eq!(
        refused("runs strat --human").1,
        json!({"words": "runs strat"})
    );
    assert_eq!(
        words("runs strat").unwrap_err().command(),
        "kinegraph runs strat"
    );
}

/// Of candidates at the least distance, the first in the order of the tree leads, a first word standing just before its first leaf.
///
/// Scenario: `zzzzzzz` is 7 from `serve`, from `migrate` and from the first word `runs`, and further from `describe`; `rns start` is 1 from the first word `runs` and 1 from `runs start`, its first leaf.
///
/// Expected behavior:
/// - `zzzzzzz` is led by `kinegraph describe serve`, the first of the three in the tree;
/// - `rns start` is led by `kinegraph runs`.
#[test]
fn of_candidates_at_one_distance_the_first_in_the_tree_leads() {
    assert_eq!(next("zzzzzzz")[0], "kinegraph describe serve");
    assert_eq!(next("rns start")[0], "kinegraph runs");
}

/// A word of a candidate that has no given word in its place counts its length, so a longer path is no nearer for the words that were not given.
///
/// Scenario: a tree of `sarve now`, under `sarve`, and `serve`, with no name of another kind, and `describe` given `sxrve`, which is 1 from `sarve` and from `serve`. `describe` measures names alone, and `sarve now` comes before `serve` byte by byte, so this count alone tells the two apart. The reader of words measures the first word `sarve` too, which is no farther than a path under it and stands before it, so in a tree that the page allows the count tells none of its candidates apart.
///
/// Expected behavior:
/// - `sxrve` is led by `kinegraph describe serve`, which is 1 from it, and not by `sarve now`, which is 1 and 3 from it.
#[test]
fn a_word_with_no_given_word_in_its_place_counts_its_length() {
    let empty = json!({"type": "object", "properties": {}});
    let tree = Tree::new(
        vec![vec![
            leaf("sarve now", "kinegraph sarve now", &empty, &[]),
            leaf("serve", "kinegraph serve", &empty, &[]),
        ]],
        &[("sarve", "Start sarves, and find them.")],
    )
    .unwrap();
    let names = Names::new(&tree, Lists::default());
    let misread = describe(&names, Program::of("1.2.3", "Apache-2.0"), Some("sxrve")).unwrap_err();
    assert_eq!(
        misread.next_actions()[0].command,
        "kinegraph describe serve"
    );
}

/// Of a leaf's options at one distance from one that it lacks, those named are the first in the leaf's order.
///
/// Scenario: a leaf whose options `--bx`, `--ax`, `--cx` and `--dx`, in that order, are each 1 from `--xx`, which it is given.
///
/// Expected behavior:
/// - `closest` is `--bx`, `--ax` and `--cx`, in the leaf's order and not in the order of their names.
#[test]
fn of_options_at_one_distance_the_first_in_the_leafs_order_are_named() {
    let options = json!({"type": "object", "properties": {
        "bx": {"type": "string"},
        "ax": {"type": "string"},
        "cx": {"type": "string"},
        "dx": {"type": "string"},
    }});
    let tree = Tree::new(
        vec![vec![leaf("pick", "kinegraph pick", &options, &[])]],
        &[],
    )
    .unwrap();
    let words = ["pick", "--xx"].map(OsString::from);
    let misread = read(&tree, &words).unwrap_err();
    assert_eq!(
        Value::Object(misread.refusal().details()),
        json!({"option": "--xx", "closest": ["--bx", "--ax", "--cx"]})
    );
}

/// `unknown_option` names the option, and, where a leaf is named, at most three of the leaf's options nearest to it, and opens its next actions with the leaf's first example; before a leaf's path and where none is named, only the four switches stand.
///
/// Scenario: `serve` is given `--lisen`; `serve`'s own option `--listen` before its path; `--version` with a leaf; `--version` with the first word `runs`, before it and after it, and given a value there; the first word `runs` with `--limit=3`; and the program alone with `--bogus`, and `--version` with `--help`, given a value or not.
///
/// Expected behavior:
/// - `--lisen` holds `closest` `--listen`, `--human` and `--help`, and is followed by `serve`'s first example, its description and the program's;
/// - `--listen serve` is refused as `unknown_option` of `--listen`, its `closest` led by `--listen` itself, then `--human` and `--config`, so that the caller reads that `--listen` is the leaf's and stands after its path;
/// - `serve --version` is refused, and so are `--version runs`, `runs --version` and `--version --help`;
/// - `--version` given a value is refused as `unknown_option` of `--version` too, where a positional word or `--help` stands beside it: `runs --version=1`, `--version=1 runs` and `--version=1 --help`;
/// - `runs --limit=3` is refused as `unknown_option` of `--limit`, with no `closest`, since no leaf is named;
/// - `--bogus` alone is refused, followed by the program's description alone.
#[test]
fn an_unknown_option_names_the_nearest_of_the_leafs_options() {
    let (reason, details) = refused("serve --lisen 127.0.0.1:5463");
    assert_eq!(reason, "unknown_option");
    assert_eq!(details["option"], "--lisen");
    assert_eq!(details["closest"], json!(["--listen", "--human", "--help"]));
    assert_eq!(
        next("serve --lisen 127.0.0.1:5463"),
        [
            "kinegraph serve --listen 127.0.0.1:5463",
            "kinegraph describe serve",
            "kinegraph describe"
        ],
    );
    assert_eq!(
        refused("--listen serve"),
        (
            "unknown_option".to_owned(),
            json!({"option": "--listen", "closest": ["--listen", "--human", "--config"]})
        )
    );
    assert_eq!(refused("serve --version").1["option"], "--version");
    assert_eq!(refused("--version runs").1, json!({"option": "--version"}));
    assert_eq!(refused("runs --version").1, json!({"option": "--version"}));
    assert_eq!(
        refused("--version --help").1,
        json!({"option": "--version"})
    );
    for line in ["runs --version=1", "--version=1 runs", "--version=1 --help"] {
        assert_eq!(
            refused(line),
            ("unknown_option".to_owned(), json!({"option": "--version"})),
            "{line}"
        );
    }
    assert_eq!(
        refused("runs --limit=3"),
        ("unknown_option".to_owned(), json!({"option": "--limit"}))
    );
    assert_eq!(next("--bogus"), ["kinegraph describe"]);
}

/// An option's value before a leaf's path is a positional word, so the words spell no path, as the page's own case says.
///
/// Scenario: `--listen` and its value stand before `serve`.
///
/// Expected behavior:
/// - the words are refused as `unknown_leaf`, its `words` the value and `serve`.
#[test]
fn an_options_value_before_the_path_is_a_positional_word() {
    assert_eq!(
        refused("--listen 127.0.0.1:5463 serve"),
        (
            "unknown_leaf".to_owned(),
            json!({"words": "127.0.0.1:5463 serve"})
        ),
    );
}

/// A text that the caller gave is carried no longer than its first 128 characters, followed by `…`, in `command` and in the details.
///
/// Scenario: a word of 200 letters names no leaf; an option of 200 letters is given to `serve`; and a word of 200 letters is given to `serve`, which takes no positional argument.
///
/// Expected behavior:
/// - `words` and `command` hold the word's first 128 letters and `…`;
/// - `option` holds the option's first 128 characters and `…`;
/// - the `argument` of `serve`'s `invalid_argument` holds the word's first 128 letters and `…`.
#[test]
fn a_text_that_the_caller_gave_is_carried_no_longer_than_128_characters() {
    let long = "a".repeat(200);
    let carried = format!("{}…", "a".repeat(128));
    assert_eq!(refused(&long).1, json!({"words": carried}));
    assert_eq!(
        words(&long).unwrap_err().command(),
        format!("kinegraph {}…", "a".repeat(128))
    );
    let option = format!("--{long}");
    assert_eq!(
        refused(&format!("serve {option}")).1["option"],
        format!("--{}…", "a".repeat(126))
    );
    let details = held(&format!("serve {long}")).refusal().details();
    assert_eq!(details["argument"], json!(carried));
}

/// A variable that the program reads and refuses is the line of `invalid_variable`: of the leaf that the words name, or ask for the help of, and otherwise of the words that were read, whose next action describes the program.
///
/// Scenario: the variable `KINEGRAPH_LOG` refused for the words `check doc.json`, `check --help`, none, `runs`, `--version`, `--help` and `--verbose=yes`.
///
/// Expected behavior:
/// - each line is `invalid_variable`, with the variable and what it is to hold;
/// - the two of `check` are its command, with the leaf's description, then the program's, as their next actions;
/// - the others are the program's name and the words read as a path, `kinegraph runs` for `runs` and `kinegraph` for the rest, with the program's description as their one next action.
#[test]
fn a_refused_variable_is_the_line_of_the_leaf_or_of_the_words() {
    let refusal = ProgramRefusal::InvalidVariable(InvalidVariable {
        variable: "KINEGRAPH_LOG".to_owned(),
        expected: "a level".to_owned(),
    });
    let said = |line: &str| {
        let invocation = words(line).unwrap();
        let made = variable_line(&TREE, &invocation, &refusal).unwrap();
        let said: Value = serde_json::from_str(&made.text().unwrap()).unwrap();
        let next: Vec<Value> = (said["next_actions"].as_array().unwrap().iter())
            .map(|action| action["command"].clone())
            .collect();
        (said["command"].clone(), said["error"].clone(), next)
    };
    let error = json!({
        "reason": "invalid_variable",
        "details": {"variable": "KINEGRAPH_LOG", "expected": "a level"},
    });

    let lines = [
        "check doc.json",
        "check --help",
        "",
        "runs",
        "--version",
        "--help",
        "--verbose=yes",
    ]
    .map(said);

    let of_check = (
        json!("kinegraph check"),
        json!(["kinegraph describe check", "kinegraph describe"]),
    );
    for (command, said, next) in &lines[..2] {
        assert_eq!((command, &json!(next)), (&of_check.0, &of_check.1));
        assert_eq!(said["reason"], error["reason"]);
        assert_eq!(said["details"], error["details"]);
    }
    let commands = [
        "kinegraph",
        "kinegraph runs",
        "kinegraph",
        "kinegraph",
        "kinegraph",
    ];
    for ((command, said, next), expected) in lines[2..].iter().zip(commands) {
        assert_eq!(
            (command, next),
            (&json!(expected), &vec![json!("kinegraph describe")])
        );
        assert_eq!(said["reason"], error["reason"]);
        assert_eq!(said["details"], error["details"]);
    }
}
