// SPDX-License-Identifier: Apache-2.0
//! What the tool says of each other tool's report.
//!
//! `tests/reports/<name>.txt` is what a tool printed of faults that were planted in this repository, with `{root}` in place of its folder and `/opt` in place of a person's own, and `<name>.findings.txt` is what is to be said of it.

use std::fs;

use crate::tree::Tree;

/// Each report: its name, the form and the other keys of its check, and the stream that it was printed on.
const REPORTS: [(&str, &str, u8); 20] = [
    ("clippy", "cargo\"", 1),
    ("rustdoc", "cargo\"", 1),
    ("cargo-lint", "cargo\"", 2),
    ("cargo-deny", "cargo-deny\"", 2),
    ("cargo-test", "cargo\"\nkind = \"test\"", 1),
    ("ruff", "github\"", 1),
    ("ruff-format", "github\"", 1),
    ("oxlint", "github\"\nat = \"typescript/kinegraph\"", 1),
    ("pyright", "pyright\"", 1),
    ("pytest", "pytest\"\nkind = \"test\"\nat = \"python\"", 1),
    (
        "pytest-collect",
        "pytest\"\nkind = \"test\"\nat = \"python\"",
        1,
    ),
    ("codegen", "diff\"", 1),
    ("tsc", "tsc\"\nat = \"ui/app\"", 1),
    ("vitest", "github\"\nkind = \"test\"", 1),
    ("ast-grep", "github\"", 1),
    ("boards", "github\"", 1),
    ("generate", "github\"", 1),
    ("files", "files\"", 1),
    ("helm", "cases\"\nat = \"charts/kinegraph\"", 1),
    ("package", "cases\"\nkind = \"test\"", 1),
];

/// What each tool prints of a fault becomes one finding, and nothing else that it prints does.
///
/// Scenario: each report is printed by a check that ends badly. Among the faults are a test that fails in a helper, in a fixture, by an error that it returns, and for want of a panic; an example in the documentation; a file of tests that does not load, and one that fails as a whole; an error that no test caught; a test whose name ends as a sheet's does; faults that a program of the repository titles by a rule's word alone; rules' faults on indented lines, whose help ast-grep indents further by as much; a board whose own text holds a line that opens with `help: `; a duplicate key whose text holds a line break, and no help after it; a file under a folder named for the code of its fault; files whose names hold spaces, commas, colons and brackets; and a message that holds a percent sign, the text of an escape and a carriage return before its line break, each escaped as GitHub's form asks. Beside them stand warnings, sums, and lines that look like a fault's.
///
/// Expected behavior:
/// - the run exits 1, with the findings that are written beside the report: each at the file and the line that the tool names, or at the member where it names none, and with the tool's own help as its fix where it gives any;
/// - a fault titled by a rule's word alone is said under that word, and a test whose title ends as a sheet's name does, or that is a file's name, is said as a test, as is an error that no test caught;
/// - what the form escapes is said as it was written, each escape read once;
/// - the fix is the help on the last line alone, and a line before it that opens with `help: ` stays in the message;
/// - a last line that does not open with `help: ` is the message's, as every line before it is.
#[test]
fn what_a_tool_prints_of_a_fault_becomes_a_finding() {
    for (name, form, stream) in REPORTS {
        let run = format!("run = \"sh says.sh said.txt 1 {stream}\"\nreport = \"{form}");
        let tree = Tree::new(
            &format!("report-{name}"),
            &format!(
                "[member.one]\nholds = \"\"\n[member.one.check.its]\n{run}\nfix = \"See `{{code}}`.\"\n"
            ),
        );
        let [report, findings] = ["txt", "findings.txt"].map(|kind| {
            let reports = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reports");
            fs::read_to_string(format!("{reports}/{name}.{kind}")).unwrap()
        });
        tree.write("said.txt", &report);

        let said = tree.xtask("verify");

        assert_eq!(
            (said.exit, said.out),
            (Some(1), findings),
            "{name}: {}",
            said.err
        );
    }
}
