// SPDX-License-Identifier: Apache-2.0
//! `closed.toml` and the tables: a row is closed by what holds it, and `write` makes of the lists and the entries a table of each list, which no hand writes.

use replay::{Json, Slot};

use crate::cases::ADDS;
use crate::folder::Folder;
use crate::listing::{CAPABILITIES, CAPABLE, EXPLAINED, EXPLANATIONS};
use crate::stand_in::{answer, number};

/// Entries of each form of holder: a test, a section of a page, a file, and a reason for a dropped record.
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

/// A page whose heading `Too cold` stands only in a fenced block of code, and whose heading `Too hot` stands after it.
const PAGE: &str = "# Brewing\n\nHow a pot is brewed.\n\n```text\n## Too cold\n```\n\n## Too hot\n\nThe water boils.\n";

/// A file of Rust code: a test, a test under an attribute of more than one line, and names that no test holds, in a plain function, in a comment and in a text.
const CODE: &str = r##"#[test]
fn a_roast_is_dark_or_light() {}

/// Roasts a pot.
#[roaster::test]
#[should_panic(
    expected = "burnt"
)]

async fn a_roast_can_burn() {}

/// Roasts a pot strong.
pub fn a_roast_is_strong() {}

// #[test]
// fn a_roast_is_mild() {}

const SAID: &str = "#[test] fn a_roast_is_bitter() {}";
"##;

/// Returns a folder of the test `test` whose lists hold the invented rows, whose repository holds and tracks a page, a file of code, Python tests, a link and an ignored page, and whose `closed.toml` holds `closed`.
fn folder(test: &str, closed: &str) -> Folder {
    let folder = Folder::new(test);
    folder.lines(CAPABILITIES, &CAPABLE);
    folder.lines(EXPLANATIONS, &EXPLAINED);
    folder.write("docs/brewing.md", PAGE);
    folder.write("src/lib.rs", CODE);
    folder.write(
        "tests/test_roast.py",
        "class TestRoast:\n    def test_a_roast_keeps_its_beans(self):\n        pass\n",
    );
    folder.write("brew/roast.py", "def test_a_roast_is_sweet():\n    pass\n");
    std::os::unix::fs::symlink("brewing.md", folder.path("docs/link.md")).unwrap();
    folder.write(".gitignore", "docs/notes.md\n");
    folder.write("docs/notes.md", "# Notes\n");
    folder.write("closed.toml", closed);
    folder.based();
    folder
}

/// A row is closed by what holds it, and the tables say so.
///
/// Scenario: `closed.toml` closes two options by a test, a code by a section of a page, a module that gives nothing else by a file, and a record as dropped, with the reason; `write` makes the tables.
///
/// Expected behavior:
/// - `write` says that it wrote the table of each recorded list;
/// - `parity.toml` holds each capability, in its list's order, with what holds each closed one, and counts them;
/// - `explanations.toml` holds the record with its reason, and the module open;
/// - `check` exits 0, prints no finding, and says that five rows of seven are closed.
#[test]
fn a_row_is_closed_by_what_holds_it() {
    let folder = folder("a_row_is_closed_by_what_holds_it", CLOSED);

    let written = folder.judge("write", &|_, _| None);
    let said = folder.check();

    assert_eq!(written.exit, Some(0), "{}", written.out);
    assert!(
        written
            .err
            .ends_with("; the table of each recorded list is written\n"),
        "{}",
        written.err
    );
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

/// Asserts that an entry that closes the code `1a2b3c4d5e` by `holder`, in the folder of the test `test`, is refused at its first line with a finding of the rule `closed` that holds `says`.
fn refused_at_the_entry(test: &str, holder: &str, says: &str) {
    let closed = format!("[[closed]]\nkind = \"code\"\nids = [\"1a2b3c4d5e\"]\n{holder}\n");
    let folder = folder(test, &closed);
    folder.judge("write", &|_, _| None);

    let said = folder.check();

    assert_eq!(said.exit, Some(1), "{holder}");
    let findings = said.findings();
    let [(rule, place, message)] = findings.as_slice() else {
        panic!("{holder}: {findings:?}");
    };
    assert_eq!(
        (rule.as_str(), place.clone()),
        ("closed", format!("{}:1", folder.path("closed.toml"))),
        "{holder}"
    );
    assert!(message.contains(says), "{holder}: {message}");
}

/// An entry whose holder the repository lacks is refused at the entry.
///
/// Scenario: in turn, an entry names a file that the repository lacks; a file that it ignores; a file that is a link; a heading that its page holds only in a fenced block of code; and a test that no file of code defines.
///
/// Expected behavior:
/// - each run exits 1 with one finding of the rule `closed`, at the entry's first line in `closed.toml`, which says what the repository lacks, or that the file is a link.
#[test]
fn an_entry_whose_holder_is_not_there_is_refused() {
    let planted = [
        (
            "file = \"docs/roasting.md\"",
            "`docs/roasting.md` is no file of the repository",
        ),
        (
            "file = \"docs/notes.md\"",
            "`docs/notes.md` is no file of the repository",
        ),
        (
            "file = \"docs/link.md\"",
            "`docs/link.md` is a link, and a holder is a file of the repository itself",
        ),
        (
            "file = \"docs/brewing.md\"\nsection = \"Too cold\"",
            "`docs/brewing.md` has no heading `Too cold`",
        ),
        (
            "test = \"a_roast_is_blue\"",
            "no test of the repository is named `a_roast_is_blue`",
        ),
    ];
    for (holder, says) in planted {
        refused_at_the_entry(
            "an_entry_whose_holder_is_not_there_is_refused",
            holder,
            says,
        );
    }
}

/// A test holds a row only where it is a test: a Rust `fn` under a test's attribute, or a Python `def test_…` in a file `test_*.py`.
///
/// Scenario: in turn, an entry names a plain `pub fn`; a name that stands only in a comment; one that stands only in a text; a prefix of a test's name; and a `def test_…` in a file not named `test_*.py`. Then an entry names a Python test of a class, and a Rust test under `#[roaster::test]` and an attribute of three lines.
///
/// Expected behavior:
/// - each of the first five runs exits 1 with one finding of the rule `closed` at the entry, which says that no test of the repository is named so;
/// - each of the last two exits 0 and prints no finding.
#[test]
fn a_test_holds_a_row_only_where_it_is_a_test() {
    let test = "a_test_holds_a_row_only_where_it_is_a_test";
    for name in [
        "a_roast_is_strong",
        "a_roast_is_mild",
        "a_roast_is_bitter",
        "a_roast_is_dark",
        "test_a_roast_is_sweet",
    ] {
        let says = format!("no test of the repository is named `{name}`");
        refused_at_the_entry(test, &format!("test = \"{name}\""), &says);
    }
    for name in ["test_a_roast_keeps_its_beans", "a_roast_can_burn"] {
        let closed =
            format!("[[closed]]\nkind = \"code\"\nids = [\"1a2b3c4d5e\"]\ntest = \"{name}\"\n");
        let folder = folder(test, &closed);
        folder.judge("write", &|_, _| None);

        let said = folder.check();

        assert_eq!((said.exit, said.out.as_str()), (Some(0), ""), "{name}");
    }
}

/// An entry out of its form is refused, and nothing is written while one stands.
///
/// Scenario: in turn, an entry names no kind of row; no id; two holders; none; a section without a file; a section of a file that is no page; a test by what is no name; a capability dropped; an empty text; and a member that an entry has not. `write` runs over each.
///
/// Expected behavior:
/// - each `write` exits 1, prints one finding of the rule `closed` in `closed.toml` that says what is wrong, and writes no table;
/// - a word that is no kind of row is told the kinds of each list.
#[test]
fn an_entry_out_of_its_form_is_refused() {
    let one = "[[closed]]\nkind = \"code\"\nids = [\"1a2b3c4d5e\"]\n";
    let planted = [
        (
            "[[closed]]\nkind = \"roast\"\nids = [\"1a2b3c4d5e\"]\ntest = \"a_roast_is_dark_or_light\"\n".to_owned(),
            "`roast` is no kind of row: the kinds of `lists/capabilities.jsonl` are `code`, `constant`, `field`, `kind`, `nothing`, `operator`, `option`, `port`, `provider`, `route` and `trigger`, and those of `lists/explanations.jsonl` are `document`, `guide`, `module`, `record` and `skill`",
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
            format!("{one}file = \"src/lib.rs\"\nsection = \"Too hot\"\n"),
            "`src/lib.rs` is no page: a page ends in `.md`",
        ),
        (
            format!("{one}test = \"a roast\"\n"),
            "its `test` `a roast` is no name of a test",
        ),
        (
            format!("{one}dropped = \"No pot boils now.\"\n"),
            "a row of the kind `code` is a capability, which is held by a file or a test, and never dropped",
        ),
        (format!("{one}test = \" \"\n"), "a text of the entry is empty"),
        (
            format!("{one}test = \"a_roast_is_dark_or_light\"\nsince = 2026\n"),
            "it is not a list of entries",
        ),
    ];
    for (closed, says) in planted {
        let folder = folder("an_entry_out_of_its_form_is_refused", &closed);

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
fn an_entry_of_no_row_or_of_a_closed_row_is_refused() {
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
        let folder = folder("an_entry_of_no_row_or_of_a_closed_row_is_refused", &closed);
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

/// Nothing is written while a recorded list or `closed.toml` is out of its form, though a case passes.
///
/// Scenario: after `write` has made the tables, the vectors gain a case that a stand-in slot answers as recorded and `passed.txt` lacks. Then in turn: the capabilities gain a sound row and a line that is no row; `closed.toml` holds only an entry out of its form; and `closed.toml` holds a byte that no UTF-8 text holds in the reason of its dropped record, on its twentieth line. `write` runs over each; then over the sound folder.
///
/// Expected behavior:
/// - each of the three exits 1 with one finding, of the rule `row` at the list's seventh line, or of the rule `closed` at the entry's line or the line of the byte;
/// - each leaves `passed.txt` empty and both tables as they were;
/// - the last `write` exits 0 and adds the case to `passed.txt`.
#[test]
fn nothing_is_written_while_a_list_or_closed_is_out_of_its_form() {
    let folder = folder(
        "nothing_is_written_while_a_list_or_closed_is_out_of_its_form",
        CLOSED,
    );
    folder.judge("write", &|_, _| None);
    folder.vectors("3-expressions.jsonl", &[ADDS]);
    let filled = |_: usize, _: &str| Some((|_: &Json| answer(number("3.5"))) as Slot);
    let tables = ["parity.toml", "explanations.toml"].map(|table| folder.read(table));
    let mut sound = CAPABLE.to_vec();
    sound.push(r#"{"row":"route","id":"6d6d6d6d6d","name":"/brew"}"#);
    let mut unsound = sound.clone();
    unsound.push(r#"{"row":"trigger","id":"7e7e7e7e7e"}"#);
    let mut unread = CLOSED.as_bytes().to_vec();
    unread.insert(CLOSED.find("It chose").unwrap(), 0xff);
    let planted: [(&[&str], Vec<u8>, &str, String); 3] = [
        (
            &unsound,
            CLOSED.into(),
            "row",
            format!("{}:7", folder.path(CAPABILITIES)),
        ),
        (
            &CAPABLE,
            b"[[closed]]\nkind = \"roast\"\nids = [\"1a2b3c4d5e\"]\ntest = \"a_roast_is_dark_or_light\"\n".to_vec(),
            "closed",
            format!("{}:1", folder.path("closed.toml")),
        ),
        (
            &CAPABLE,
            unread,
            "closed",
            format!("{}:20", folder.path("closed.toml")),
        ),
    ];
    for (capabilities, closed, rule, place) in planted {
        folder.lines(CAPABILITIES, capabilities);
        folder.write("closed.toml", closed);

        let said = folder.judge("write", &filled);

        assert_eq!(said.exit, Some(1), "{place}");
        assert_eq!(said.places(), [(rule.to_owned(), place.clone())]);
        assert_eq!(folder.read("passed.txt"), "", "{place}");
        assert_eq!(
            ["parity.toml", "explanations.toml"].map(|table| folder.read(table)),
            tables,
            "{place}"
        );
    }
    folder.lines(CAPABILITIES, &sound);
    folder.write("closed.toml", CLOSED);
    let said = folder.judge("write", &filled);
    assert_eq!(said.exit, Some(0), "{}", said.out);
    assert_eq!(folder.read("passed.txt"), "3/add/1519e2f276\n");
}

/// A table is what `write` makes, and no hand: one changed, one cut short, one missing, and one that stands without its list are refused.
///
/// Scenario: after `write`, a line of `parity.toml` is changed; then `parity.toml` is cut to its first nine lines; then `explanations.toml` is taken out; then the list of explanations is taken out, and its table put back.
///
/// Expected behavior:
/// - each run exits 1 with one finding of the rule `generated`: at the changed line; at the last line of the file cut short, and never past it; at line 1, that the table is not there; at line 1, that it stands without its list;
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
    let cut: String = PARITY.split_inclusive('\n').take(9).collect();
    folder.write("parity.toml", cut);
    let short = folder.check();
    folder.write("parity.toml", PARITY);
    folder.remove("explanations.toml");
    let missing = folder.check();
    folder.remove(EXPLANATIONS);
    folder.write("explanations.toml", &explanations);
    let alone = folder.check();
    folder.judge("write", &|_, _| None);

    let expected = [
        (changed, "parity.toml", 14, "it is not what `write` makes"),
        (short, "parity.toml", 9, "it is not what `write` makes"),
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
