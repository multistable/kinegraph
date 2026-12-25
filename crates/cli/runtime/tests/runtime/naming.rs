// SPDX-License-Identifier: Apache-2.0
//! What `describe` answers for a name of each of the six kinds of command line §7, read from the planted lists and pages, and how it refuses a name of none (command line §5, §7).

use kinegraph_cli_runtime::{describe, description_line, unread};
use output::Program;
use serde_json::{Value, json};

use crate::planted::{NAMES, PAGES, TREE};

/// Returns the line of what `describe` answers for `name` over the planted names, or of its refusal, read back as JSON.
fn described(name: &str) -> Value {
    let program = Program::of("1.2.3", "Apache-2.0");
    let line = match describe(&NAMES, program, Some(name)) {
        Ok(found) => description_line(&TREE, Some(name), &found).unwrap(),
        Err(misread) => misread.line().unwrap(),
    };
    serde_json::from_str(&line.text().unwrap()).unwrap()
}

/// Returns the senses that `describe` answers `name` with alone, once its next actions are found to describe the program.
fn senses(name: &str) -> Vec<Value> {
    let line = described(name);
    let result = line["result"].as_object().unwrap();
    assert_eq!(result.keys().collect::<Vec<_>>(), ["senses"], "{name}");
    assert_eq!(
        line["next_actions"],
        json!([{"command": "kinegraph describe", "description": "Describe the program: its version, and every leaf of its tree."}]),
        "{name}"
    );
    result["senses"].as_array().unwrap().clone()
}

/// Returns the kind of each sense of `senses`, the name of its one member.
fn kinds(senses: &[Value]) -> Vec<String> {
    (senses.iter())
        .map(|sense| {
            let members = sense.as_object().unwrap();
            assert_eq!(members.len(), 1, "{sense}");
            members.keys().next().unwrap().clone()
        })
        .collect()
}

/// Returns the pages of the word's senses of `senses`, in their order.
fn pages(senses: &[Value]) -> Vec<&str> {
    (senses.iter())
        .map(|sense| sense["word"]["page"].as_str().unwrap())
        .collect()
}

/// A name of each kind that is no leaf is answered with its senses alone, each of its kind, and a leaf's path that is also a word with its leaf and those senses beside it.
///
/// Scenario: `describe` is given `unknown_leaf` and `not_found`, reasons; `not_json`, a rule; `end`, an event; `mode`, a setting; `type`, a word; and `check`, a leaf's path that three rows give a meaning.
///
/// Expected behavior:
/// - each of the first six is answered under `senses` alone with one sense of its kind, and its next action describes the program;
/// - `unknown_leaf`'s sense holds no `status` and `not_found`'s holds 404; `mode`'s description is what the settings page's row says of it; `end`'s is the line's sentence of it;
/// - `check` is answered with its leaf under `leaf` and three word's senses beside it, and its next action describes the program.
#[test]
fn a_name_of_each_kind_is_answered_with_its_senses() {
    for (name, kind) in [
        ("unknown_leaf", "reason"),
        ("not_found", "reason"),
        ("not_json", "rule"),
        ("end", "event"),
        ("mode", "setting"),
        ("type", "word"),
    ] {
        assert_eq!(kinds(&senses(name)), [kind], "{name}");
    }
    assert!(senses("unknown_leaf")[0]["reason"].get("status").is_none());
    assert_eq!(senses("not_found")[0]["reason"]["status"], 404);
    assert_eq!(
        senses("mode")[0],
        json!({"setting": {"setting": "mode", "description": "How the server runs"}})
    );
    assert_eq!(senses("end")[0]["event"]["event"], "end");

    let check = described("check");
    assert_eq!(check["result"]["leaf"]["path"], "check");
    let beside = check["result"]["senses"].as_array().unwrap();
    assert_eq!(kinds(beside), ["word", "word", "word"]);
    assert_eq!(
        check["next_actions"],
        json!([{"command": "kinegraph describe", "description": "Describe the program: its version, and every leaf of its tree."}])
    );
}

/// A name's senses come by their kind, then those of a word by their pages' file names, byte by byte, and by the pages' rows.
///
/// Scenario: `ready`, an event's name and a word of the page `b.md`; and `check`, a word of `a.md`, of `b.md` and of contexts §3, whose pages are handed `b.md` first.
///
/// Expected behavior:
/// - `ready`'s senses are the event's, then the word's;
/// - `check`'s are those of `a.md`, `b.md` and `contexts.md`, in that order, and that of contexts §3 holds its part.
#[test]
fn a_name_s_senses_come_in_their_order() {
    assert_eq!(kinds(&senses("ready")), ["event", "word"]);
    let check = described("check");
    let check = check["result"]["senses"].as_array().unwrap();
    assert_eq!(pages(check), ["a.md", "b.md", "contexts.md"]);
    assert_eq!(
        check[2]["word"]["part"],
        "the repository, in [`AGENTS.md`](../../AGENTS.md), and the [command line](cli.md) page"
    );
}

/// A row gives a word a meaning in a page's Words, in a context page's Language where it defines the word, and in contexts §3 where its part names a part of the program or a page, and gives none in a `Not said` table, in a `Defined on` table, or in contexts §3 where its meaning opens *not said* or its part names a hub alone.
///
/// Scenario: `answer`, which a `Defined on` row points to, a row of contexts §3 of runs defines, and a second row's meaning opens *not said* of; `check`, which a `Not said` row and a row of the tools' hub alone name too; and `elsewhere`, which a table under no Words or Language heading names.
///
/// Expected behavior:
/// - `answer` has the one sense of contexts §3's runs row, with its part and its meaning as the row writes them;
/// - none of `check`'s senses is that of the `Not said` row or the hub's row;
/// - `elsewhere` is refused as `unknown_leaf`.
#[test]
fn the_rows_that_give_a_word_a_meaning() {
    assert_eq!(
        senses("answer"),
        [json!({"word": {
            "word": "answer",
            "page": "contexts.md",
            "part": "runs",
            "meaning": "what a person gives an approval",
        }})]
    );
    let check = described("check");
    let meanings: Vec<&str> = (check["result"]["senses"].as_array().unwrap().iter())
        .map(|sense| sense["word"]["meaning"].as_str().unwrap())
        .collect();
    assert!(!meanings.contains(&"judge"), "{meanings:?}");
    assert!(
        !meanings.contains(&"a command that a change owes"),
        "{meanings:?}"
    );
    assert_eq!(described("elsewhere")["error"]["reason"], "unknown_leaf");
}

/// A name matches a row by each term in bold of its first cell, without the code marks around it; what follows a comma names nothing, and a term may be of two words.
///
/// Scenario: `type` and `fit`, of one cell; `unknown`, in code marks in bold; `command line`, two words in bold; and `doctor`, which follows `check`'s comma in code marks.
///
/// Expected behavior:
/// - `type` and `fit` have the same one sense, whose `word` is the cell as written;
/// - `unknown` and `command line` are each answered with one word's sense;
/// - `doctor` and `` `unknown` `` are refused as `unknown_leaf`.
#[test]
fn a_name_matches_a_row_by_its_terms_in_bold() {
    assert_eq!(senses("type"), senses("fit"));
    assert_eq!(senses("type")[0]["word"]["word"], "**type**, **fit**");
    assert_eq!(kinds(&senses("unknown")), ["word"]);
    assert_eq!(kinds(&senses("command line")), ["word"]);
    for name in ["doctor", "`unknown`"] {
        assert_eq!(described(name)["error"]["reason"], "unknown_leaf", "{name}");
    }
}

/// A word that is a name of none of the six kinds is refused as `unknown_leaf`, and so is a setting that the settings page does not describe.
///
/// Scenario: `describe` is given a run's id, `usage`, `caller`, `destructive`, `not_toml`, and `held`, a setting of the list with no row of the settings page.
///
/// Expected behavior:
/// - each is refused as `unknown_leaf`, its `args` holding the name.
#[test]
fn a_word_that_names_no_kind_is_refused() {
    for name in [
        "run_01JF8ZQ0V7Q3",
        "usage",
        "caller",
        "destructive",
        "not_toml",
        "held",
    ] {
        let line = described(name);
        assert_eq!(line["error"]["reason"], "unknown_leaf", "{name}");
        assert_eq!(line["args"], json!({"name": name}), "{name}");
    }
}

/// A refused name is led by the name nearest to it of the six kinds, and of names at one distance by the first in the order of command line §7's table.
///
/// Scenario: `describe` is given `not_foun`, 1 from the reason `not_found`; and `not_jsox`, 1 from the rule `not_json` and from the word `not_jsoa`.
///
/// Expected behavior:
/// - `not_foun` is led by `kinegraph describe not_found`, said to be the name nearest to what was asked;
/// - `not_jsox` by `kinegraph describe not_json`, the rule, before the word.
#[test]
fn a_refused_name_is_led_by_the_name_nearest_to_it() {
    assert_eq!(
        described("not_foun")["next_actions"][0],
        json!({
            "command": "kinegraph describe not_found",
            "description": "Describe `not_found`, the name nearest to what was asked.",
        })
    );
    assert_eq!(
        described("not_jsox")["next_actions"][0]["command"],
        "kinegraph describe not_json"
    );
}

/// A next action writes each word of the nearest name as one shell word, so that it runs as it is written, and says the name as it is.
///
/// Scenario: `describe` is given `stores version`, 1 from the planted word `store's version`; then the words that a shell makes of the next action's command after `kinegraph describe`, `store's` and `version`.
///
/// Expected behavior:
/// - the refusal is led by `kinegraph describe 'store'\''s' version`, its first word in single quotes and its second bare, and its description names `store's version` unquoted;
/// - `describe` of `store's` and `version`, one space apart, answers the word's one sense.
#[test]
fn the_nearest_name_is_written_as_shell_words() {
    assert_eq!(
        described("stores version")["next_actions"][0],
        json!({
            "command": "kinegraph describe 'store'\\''s' version",
            "description": "Describe `store's version`, the name nearest to what was asked.",
        })
    );
    let shell_made = ["store's", "version"].join(" ");
    assert_eq!(kinds(&senses(&shell_made)), ["word"]);
}

/// The reader names each row of a table of words that is of a form it does not know, by its page and the row, and none of a form that it knows.
///
/// Scenario: the planted pages, then a page whose Words row names no term in bold, whose Words table has another header, and whose contexts §3 row names a part of no form that gives a sense or none; then a page whose Words heading has no number, and one whose table is written without its outer pipes.
///
/// Expected behavior:
/// - the planted pages have no row unread;
/// - each of the three rows is named, as its page's file name and the row;
/// - each of the last two pages is named as a page with no table of words.
#[test]
fn a_row_of_a_form_that_the_reader_does_not_know_is_named() {
    assert_eq!(unread(&PAGES), Vec::<String>::new());
    let words = "## 2. Words\n\n| Word | Meaning |\n|---|---|\n| plain | no term in bold |\n\n| Term | Meaning |\n|---|---|\n| **other** | another header |\n";
    let contexts = "## 3. Where\n\n| Word | Part | What it means there |\n|---|---|---|\n| run | somewhere else | a run |\n";
    assert_eq!(
        unread(&[("w.md", words), ("contexts.md", contexts)]),
        [
            "w.md: | plain | no term in bold |",
            "w.md: | **other** | another header |",
            "contexts.md: | run | somewhere else | a run |",
        ]
    );
    let unnumbered = "## Words\n\n| Word | Meaning |\n|---|---|\n| **run** | a run |\n";
    let unpiped = "## 2. Words\n\nWord | Meaning\n---|---\n**run** | a run\n";
    assert_eq!(
        unread(&[("u.md", unnumbered), ("p.md", unpiped)]),
        ["u.md: no table of words", "p.md: no table of words"]
    );
}
