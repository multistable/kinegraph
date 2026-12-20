// SPDX-License-Identifier: Apache-2.0
//! `closed.toml` and the tables: a row is closed by what holds it, and `write` makes of the lists and the closures a table of each list, which no hand writes.

use crate::folder::Folder;
use crate::listing::{CAPABILITIES, CAPABLE, EXPLAINED, EXPLANATIONS};

/// Closures of each form of holder: a test, a section of a page, a file, and a reason for a dropped record.
const CLOSED: &str = r#"[[closed]]
kind = "option"
ids = ["2b2b2b2b2b", "3c3c3c3c3c"]
test = "a_roast_is_dark_or_light"

[[closed]]
kind = "code"
ids = ["1a2b3c4d5e"]
file = "docs/brewing.md"
section = "Too hot"

[[closed]]
kind = "nothing"
ids = ["5e5e5e5e5e"]
file = "src/lib.rs"

[[closed]]
kind = "record"
ids = ["8b8b8b8b8b"]
dropped = "It chose a roast that no engine offers now."
"#;

/// The table that `write` makes of the capabilities and `CLOSED`.
const PARITY: &str = r#"# Written by `cargo run --package replay -- write conformance` from `lists/capabilities.jsonl` and `closed.toml`, and never by hand.
# 5 rows: 4 closed, 1 open.

[[row]]
kind = "code"
id = "1a2b3c4d5e"
name = "brew.too_hot"
file = "docs/brewing.md"
section = "Too hot"

[[row]]
kind = "constant"
id = "0f0f0f0f0f"
name = "MOST_CUPS"

[[row]]
kind = "nothing"
id = "5e5e5e5e5e"
file = "src/lib.rs"

[[row]]
kind = "option"
id = "2b2b2b2b2b"
name = "Roast.DARK"
test = "a_roast_is_dark_or_light"

[[row]]
kind = "option"
id = "3c3c3c3c3c"
name = "Roast.LIGHT"
test = "a_roast_is_dark_or_light"
"#;

/// Returns a folder of the test `test` whose lists hold the invented rows, whose repository holds a page and a file of code, and whose `closed.toml` holds `closed`.
fn folder(test: &str, closed: &str) -> Folder {
    let folder = Folder::new(test);
    folder.lines(CAPABILITIES, &CAPABLE);
    folder.lines(EXPLANATIONS, &EXPLAINED);
    folder.write(
        "docs/brewing.md",
        "# Brewing\n\nHow a pot is brewed.\n\n## Too hot\n\nThe water boils.\n",
    );
    folder.write("src/lib.rs", "#[test]\nfn a_roast_is_dark_or_light() {}\n");
    folder.write("closed.toml", closed);
    folder
}

/// A row is closed by what holds it, and the tables say so.
///
/// Scenario: `closed.toml` closes two options by a test, a code by a section of a page, a module that gives nothing else by a file, and a record as dropped, with the reason; `write` makes the tables.
///
/// Expected behavior:
/// - `parity.toml` holds each capability, in its list's order, with what holds each closed one, and counts them;
/// - `explanations.toml` holds the record with its reason, and the module open;
/// - `check` exits 0, prints no finding, and says that five rows of seven are closed.
#[test]
fn a_row_is_closed_by_what_holds_it() {
    let folder = folder("a_row_is_closed_by_what_holds_it", CLOSED);

    let written = folder.judge("write", &|_, _| None);
    let said = folder.check();

    assert_eq!(written.exit, Some(0), "{}", written.out);
    assert_eq!(folder.read("parity.toml"), PARITY);
    let explanations = folder.read("explanations.toml");
    assert!(
        explanations.contains("# 2 rows: 1 closed, 1 open.\n\n[[row]]\nkind = \"module\"\nid = \"7a7a7a7a7a\"\n\n[[row]]\nkind = \"record\"\nid = \"8b8b8b8b8b\"\ndropped = \"It chose a roast that no engine offers now.\"\n"),
        "{explanations}"
    );
    assert_eq!((said.exit, said.out.as_str()), (Some(0), ""));
    assert!(
        said.err.contains("replay: 7 rows: 5 closed, 2 open\n"),
        "{}",
        said.err
    );
}

/// A closure whose holder the repository lacks is refused at the entry.
///
/// Scenario: in turn, an entry names a file that the repository lacks, a heading that its page lacks, and a test that no file of code defines.
///
/// Expected behavior:
/// - each run exits 1 with one finding of the rule `closed`, at the entry's first line in `closed.toml`, which says what the repository lacks.
#[test]
fn a_closure_whose_holder_is_not_there_is_refused() {
    let planted = [
        (
            "file = \"docs/roasting.md\"",
            "`docs/roasting.md` is no file of the repository",
        ),
        (
            "file = \"docs/brewing.md\"\nsection = \"Too cold\"",
            "`docs/brewing.md` has no heading `Too cold`",
        ),
        (
            "test = \"a_roast_is_blue\"",
            "no file of code of the repository defines the test `a_roast_is_blue`",
        ),
    ];
    for (holder, says) in planted {
        let closed = format!("[[closed]]\nkind = \"code\"\nids = [\"1a2b3c4d5e\"]\n{holder}\n");
        let folder = folder("a_closure_whose_holder_is_not_there_is_refused", &closed);
        folder.judge("write", &|_, _| None);

        let said = folder.check();

        assert_eq!(said.exit, Some(1), "{holder}");
        let findings = said.findings();
        let [(rule, place, message)] = findings.as_slice() else {
            panic!("{holder}: {findings:?}");
        };
        assert_eq!(
            (rule.as_str(), place.clone()),
            ("closed", format!("{}:1", folder.path("closed.toml")))
        );
        assert!(message.contains(says), "{message}");
    }
}

/// An entry out of the form of a closure is refused, and nothing is written while one stands.
///
/// Scenario: in turn, an entry names no kind of row; no id; two holders; none; a section without a file; a capability dropped; an empty text; and a member that a closure has not. `write` runs over each.
///
/// Expected behavior:
/// - each `write` exits 1, prints one finding of the rule `closed` in `closed.toml` that says what is wrong, and writes no table.
#[test]
fn a_closure_out_of_its_form_is_refused() {
    let one = "[[closed]]\nkind = \"code\"\nids = [\"1a2b3c4d5e\"]\n";
    let planted = [
        (
            "[[closed]]\nkind = \"roast\"\nids = [\"1a2b3c4d5e\"]\ntest = \"a_roast_is_dark_or_light\"\n".to_owned(),
            "`roast` is no kind of row",
        ),
        (
            "[[closed]]\nkind = \"code\"\nids = []\ntest = \"a_roast_is_dark_or_light\"\n".to_owned(),
            "the entry names no row",
        ),
        (
            format!("{one}test = \"a_roast_is_dark_or_light\"\nfile = \"src/lib.rs\"\n"),
            "no holder, or more than one",
        ),
        (one.to_owned(), "no holder, or more than one"),
        (
            format!("{one}test = \"a_roast_is_dark_or_light\"\nsection = \"Too hot\"\n"),
            "`section` stands without `file`",
        ),
        (
            format!("{one}dropped = \"No pot boils now.\"\n"),
            "a row of the kind `code` is a capability, which is held by a file or a test, and never dropped",
        ),
        (format!("{one}test = \" \"\n"), "a text of the entry is empty"),
        (
            format!("{one}test = \"a_roast_is_dark_or_light\"\nsince = 2026\n"),
            "it is not a list of closures",
        ),
    ];
    for (closed, says) in planted {
        let folder = folder("a_closure_out_of_its_form_is_refused", &closed);

        let said = folder.judge("write", &|_, _| None);

        assert_eq!(said.exit, Some(1), "{closed}");
        let findings = said.findings();
        let [(rule, place, message)] = findings.as_slice() else {
            panic!("{closed}: {findings:?}");
        };
        assert_eq!(rule, "closed", "{closed}");
        assert!(place.starts_with(&folder.path("closed.toml")), "{place}");
        assert!(message.contains(says), "{closed}: {message}");
        assert!(!folder.has("parity.toml"), "{closed}");
    }
}

/// An entry that names a row of no list, or a row that another entry closes, is refused at the id.
///
/// Scenario: an entry names an id that no row of its kind holds; then two entries close one option.
///
/// Expected behavior:
/// - each run exits 1 with one finding of the rule `closed`, at the id's line: it names no row of the list; it is closed on the first entry's line too.
#[test]
fn a_closure_of_no_row_or_twice_is_refused() {
    let entry = |ids: &str| {
        format!(
            "[[closed]]\nkind = \"option\"\nids = [{ids}]\ntest = \"a_roast_is_dark_or_light\"\n\n"
        )
    };
    let planted = [
        (
            entry("\"1a2b3c4d5e\""),
            3,
            "`option 1a2b3c4d5e` names no row of `lists/capabilities.jsonl`",
        ),
        (
            format!("{}{}", entry("\"2b2b2b2b2b\""), entry("\"2b2b2b2b2b\"")),
            8,
            "the row `option 2b2b2b2b2b` is closed on line 3 too",
        ),
    ];
    for (closed, line, says) in planted {
        let folder = folder("a_closure_of_no_row_or_twice_is_refused", &closed);
        folder.judge("write", &|_, _| None);

        let said = folder.check();

        assert_eq!(said.exit, Some(1), "{closed}");
        let findings = said.findings();
        let [(rule, place, message)] = findings.as_slice() else {
            panic!("{closed}: {findings:?}");
        };
        assert_eq!(
            (rule.as_str(), place.clone()),
            ("closed", format!("{}:{line}", folder.path("closed.toml")))
        );
        assert!(message.contains(says), "{message}");
    }
}

/// A table is what `write` makes, and no hand: one changed, one missing, and one that stands without its list are refused.
///
/// Scenario: after `write`, a line of `parity.toml` is changed; then `explanations.toml` is taken out; then the list of explanations is taken out, and its table put back.
///
/// Expected behavior:
/// - each run exits 1 with one finding of the rule `generated`: at the changed line; at line 1, that the table is not there; at line 1, that it stands without its list;
/// - `write` takes out the table of a list that is not there.
#[test]
fn a_table_written_by_hand_is_refused() {
    let folder = folder("a_table_written_by_hand_is_refused", CLOSED);
    folder.judge("write", &|_, _| None);
    let explanations = folder.read("explanations.toml");
    folder.write(
        "parity.toml",
        PARITY.replacen("name = \"MOST_CUPS\"", "name = \"FEWEST_CUPS\"", 1),
    );
    let changed = folder.check();
    folder.write("parity.toml", PARITY);
    folder.remove("explanations.toml");
    let missing = folder.check();
    folder.remove(EXPLANATIONS);
    folder.write("explanations.toml", &explanations);
    let alone = folder.check();
    folder.judge("write", &|_, _| None);

    let expected = [
        (changed, "parity.toml", 14, "it is not what `write` makes"),
        (missing, "explanations.toml", 1, "it is not there"),
        (
            alone,
            "explanations.toml",
            1,
            "it stands without its list, `lists/explanations.jsonl`",
        ),
    ];
    for (said, table, line, says) in expected {
        assert_eq!(said.exit, Some(1));
        let findings: Vec<_> = said
            .findings()
            .into_iter()
            .filter(|(rule, _, _)| rule == "generated")
            .collect();
        let [(_, place, message)] = findings.as_slice() else {
            panic!("{table}: {findings:?}");
        };
        assert_eq!(*place, format!("{}:{line}", folder.path(table)));
        assert!(message.contains(says), "{message}");
    }
    assert!(!folder.has("explanations.toml"));
}
