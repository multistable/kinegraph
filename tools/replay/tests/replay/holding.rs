// SPDX-License-Identifier: Apache-2.0
//! What holds a closed row: a file of the repository, a heading of a page or a test, each found as the head of `tools/replay/src/lists/closed.rs` says, and an entry whose holder is not there.

use crate::closing::folder;

/// A page whose heading `Too hot` stands after a block fenced by three backticks, `Just right` after one fenced by four, which a line of three does not close, and `Brewed` after one closed by a line indented two spaces; whose headings `Too cold`, `Too weak`, `Too strong`, `Too sweet`, `Too sour`, `Still brewing` and `Still steeping` stand only in fenced blocks: of three backticks, of four before and after a line of three, of tildes, of three backticks indented two spaces, of three backticks after a line of three that text follows, and of three backticks after a line of two runs of three; whose heading `Too far in` is indented one space; and whose lines `Too deep`, after seven `#`, and `Too close`, after a `#` and no space, are no headings.
pub(crate) const PAGE: &str = "# Brewing\n\nHow a pot is brewed.\n\n```text\n## Too cold\n```\n\n## Too hot\n\nThe water boils.\n\n````text\n## Too weak\n```\n## Too strong\n````\n\n## Just right\n\n~~~\n## Too sweet\n~~~\n\n  ```\n## Too sour\n  ```\n\n```\nsteep\n  ```\n\n## Brewed\n\n```\n``` and more\n## Still brewing\n```\n\n ## Too far in\n\n####### Too deep\n\n#Too close\n\n```\n``` ```\n## Still steeping\n```\n";

/// A file of Rust code: a test; a test under an attribute of more than one line; a test under a comment; a test whose attribute's line ends in a comment; a test under an attribute whose text holds an open bracket, and whose body's text a closing one, and a plain function on the next line; a test in a macro, whose name is the macro's, and a plain function after it; a test whose name is a raw one, and a plain function after it; and names that no test holds, in a plain function, in a comment and in a text.
pub(crate) const CODE: &str = r##"#[test]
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

#[test]
// why
fn a_roast_is_mild_enough() {}

#[test] // slow
fn a_roast_is_slow() {}

#[test]
#[should_panic(expected = "index [")]
fn a_roast_can_spill() { let _ = "]"; }
fn a_roast_is_cold() {}

macro_rules! roast {
    ($name:ident) => {
        #[test]
        fn $name() {}
    };
}

fn a_helper() {}

#[test]
fn r#try() {}

fn a_second_helper() {}
"##;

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
/// Scenario: in turn, an entry names a file that the repository lacks; a file that it ignores; a file that is a link; each heading that its page holds only in a fenced block: of three backticks, of four before and after a line of three, of tildes, of three backticks indented two spaces, of three backticks after a line of three that text follows, and of three backticks after a line of two runs of three; a heading indented one space; a line after seven `#`, and one after a `#` and no space; and a test that no file of code defines. Then an entry names the heading after the block of four backticks, and one names the heading after the block closed by an indented line.
///
/// Expected behavior:
/// - each of the first runs exits 1 with one finding of the rule `closed`, at the entry's first line in `closed.toml`, which says what the repository lacks, or that the file is a link;
/// - each of the last two exits 0 and prints no finding: a line of three backticks does not close a block of four, and a line indented two spaces closes a block of three.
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
            "test = \"a_roast_is_blue\"",
            "no test of the repository is named `a_roast_is_blue`",
        ),
    ];
    let test = "an_entry_whose_holder_is_not_there_is_refused";
    for (holder, says) in planted {
        refused_at_the_entry(test, holder, says);
    }
    for heading in [
        "Too cold",
        "Too weak",
        "Too strong",
        "Too sweet",
        "Too sour",
        "Still brewing",
        "Too far in",
        "Too deep",
        "Too close",
        "Still steeping",
    ] {
        let holder = format!("file = \"docs/brewing.md\"\nsection = \"{heading}\"");
        let says = format!("`docs/brewing.md` has no heading `{heading}`");
        refused_at_the_entry(test, &holder, &says);
    }
    for heading in ["Just right", "Brewed"] {
        let closed = format!(
            "[[closed]]\nkind = \"code\"\nids = [\"1a2b3c4d5e\"]\nfile = \"docs/brewing.md\"\nsection = \"{heading}\"\n"
        );
        let folder = folder(test, &closed);
        folder.judge("write", &|_, _| None);

        let said = folder.check();

        assert_eq!((said.exit, said.out.as_str()), (Some(0), ""), "{heading}");
    }
}

/// A test holds a row only where it is a test: a Rust `fn` under a test's attribute, or a Python `def test_…` in a file `test_*.py`.
///
/// Scenario: in turn, an entry names a plain `pub fn`; a name that stands only in a comment; one that stands only in a text; a prefix of a test's name; a `def test_…` in a file not named `test_*.py`; a plain `fn` after a test whose attribute's text holds an open bracket; and a plain `fn` after a test in a macro, and after a test whose name is a raw one. Then an entry names a Python test of a class; a Rust test under `#[roaster::test]` and an attribute of three lines; one under `#[test]` and a comment; one whose `#[test]` line ends in a comment; and the test whose attribute's text holds an open bracket.
///
/// Expected behavior:
/// - each of the first eight runs exits 1 with one finding of the rule `closed` at the entry, which says that no test of the repository is named so;
/// - each of the last five exits 0 and prints no finding.
#[test]
fn a_test_holds_a_row_only_where_it_is_a_test() {
    let test = "a_test_holds_a_row_only_where_it_is_a_test";
    for name in [
        "a_roast_is_strong",
        "a_roast_is_mild",
        "a_roast_is_bitter",
        "a_roast_is_dark",
        "test_a_roast_is_sweet",
        "a_roast_is_cold",
        "a_helper",
        "a_second_helper",
    ] {
        let says = format!("no test of the repository is named `{name}`");
        refused_at_the_entry(test, &format!("test = \"{name}\""), &says);
    }
    for name in [
        "test_a_roast_keeps_its_beans",
        "a_roast_can_burn",
        "a_roast_is_mild_enough",
        "a_roast_is_slow",
        "a_roast_can_spill",
    ] {
        let closed =
            format!("[[closed]]\nkind = \"code\"\nids = [\"1a2b3c4d5e\"]\ntest = \"{name}\"\n");
        let folder = folder(test, &closed);
        folder.judge("write", &|_, _| None);

        let said = folder.check();

        assert_eq!((said.exit, said.out.as_str()), (Some(0), ""), "{name}");
    }
}
