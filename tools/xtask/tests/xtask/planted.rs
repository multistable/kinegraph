// SPDX-License-Identifier: Apache-2.0
//! The planted faults: the real tools, with the repository's own settings and the commands of its `members.toml`, clippy's and rustdoc's for one crate alone, over files that each hold one fault.
//!
//! `planted/<faults>/<rule>/` holds such files, for a rule that a tool's settings switch on. No check of a member reads that folder, so no fault in it is one of the repository's. The fault is on the line after the comment that opens with `The fault: `, and on the first line where no comment does. A file that says `No fault: ` holds none: it stands at its rule's limit, where any finding fails the test. A line that ends with `// <n> times`, or `# <n> times`, is put there so often, without these words. The fault of the rule `folder-size` is its folder, where its one file is put 16 times, and 15 times in the folder `most` below it, which is none.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::tree::Tree;

/// Where faults are put: their folder, the place of the files of each rule among the code of a member, and the rules that the place is not held to.
const PLACES: [(&str, &str, &[&str]); 10] = [
    ("python", "python/kinegraph/tests/planted/{rule}", &[]),
    // A script prints.
    ("python", "packaging/planted/{rule}", &["T201"]),
    // The order is of the package's own modules.
    ("python-modules", "python/kinegraph/src/kinegraph", &[]),
    // Each is a program of its own, so that no fault hides another.
    ("rust", "crates/utils/listen/src/bin/{rule}", &[]),
    // The tool's own folders are held to the shape of a crate's.
    ("rust-tools", "tools/xtask/src/{rule}", &[]),
    // And so are the referee's, which another member's check runs.
    ("rust-tools", "tools/replay/src/{rule}", &[]),
    ("typescript", "typescript/kinegraph/src/planted/{rule}", &[]),
    // A phrase is refused in any tracked file, so its fault stands in a folder of no member's code.
    ("words", "docs/planted/{rule}", &[]),
    // Nothing reads the page's declarations, so its exports need not state their types.
    ("typescript", "ui/app/src/planted/{rule}", &["TS9010"]),
    // Beside the kit's sheet, which these rules hold.
    ("css", "ui/design-system/components/planted/{rule}", &[]),
];

/// Each planted fault is refused at its line, by the rule that its folder is named for and by no other.
///
/// Scenario: in a copy of this repository, as it stands, the faults of a language are put beside the code of each member that is written in it, and every check that is no test runs, `clippy` and `rustdoc` over the one crate that holds their faults.
///
/// Expected behavior:
/// - the run exits 1, and no tool fails;
/// - no file of the repository silences our own rules: ast-grep reads its own comment on a first line as one for the whole file, where no rule can refuse it;
/// - its findings are the planted ones, each with its rule, its file and its line, and nothing else. So a setting that is loosened, a check that is dropped and a fault in the copied code each fail here, but for a fault of clippy's or rustdoc's in another crate, which the checks of the member `crates` refuse.
#[test]
fn each_planted_fault_is_refused_by_its_own_rule_alone() {
    let tree = Tree::copy("planted");
    let search = "git grep --untracked --files-with-matches ast-grep[-]ignore -- . :!tools/xtask/planted :!tools/xtask/rules";
    let silenced = tree.run(search);
    assert_eq!((silenced.exit, silenced.out.as_str()), (Some(1), ""));
    let mut planted = BTreeSet::new();
    for (faults, place, beyond) in PLACES {
        let folder = format!("tools/xtask/planted/{faults}/");
        let listed = tree.run(&format!("git ls-files --others {folder}")).out;
        for path in listed.lines() {
            let (rule, file) = path.strip_prefix(&folder).unwrap().split_once('/').unwrap();
            let text = tree.read(path);
            let text = text.lines().map(|line| {
                let words: Vec<&str> = line.rsplitn(4, ' ').collect();
                let (code, times) = match words[..] {
                    ["times", times, "//" | "#", code] => (code.trim_end(), times.parse().unwrap()),
                    _ => (line, 1),
                };
                format!("{code}\n").repeat(times)
            });
            let text: String = text.collect();
            let said = text.lines().position(|line| line.contains("The fault: "));
            let line = said.map_or(1, |above| above + 2);
            let folder = place.replace("{rule}", rule);
            let mut put = format!("{folder}/{file}");
            tree.write(&put, &text);
            if rule == "folder-size" {
                for n in 1..16 {
                    let copy = file.replace('.', &format!("_{n}."));
                    tree.write(&format!("{folder}/{copy}"), &text);
                    tree.write(&format!("{folder}/most/{copy}"), &text);
                }
                put = folder;
            }
            if !beyond.contains(&rule) && !text.contains("No fault: ") {
                planted.insert(format!("{put}:{line}: {rule}"));
            }
        }
    }
    // The faults of clippy and of rustdoc stand in this one crate, and the checks of the member `crates` read the others.
    let members = tree
        .read("members.toml")
        .replace(
            "cargo clippy --locked --workspace",
            "cargo clippy --locked --package kinegraph-listen",
        )
        .replace(
            "cargo doc --locked --workspace",
            "cargo doc --locked --package kinegraph-listen",
        );
    tree.write("members.toml", &members);

    let said = tree.xtask("verify --fast --format json");

    assert!(said.err.contains(" and no failed tool in "), "{}", said.err);
    let found = said.out.lines().map(|line| {
        let one: Value = serde_json::from_str(line).unwrap();
        let [path, rule] = ["path", "rule"].map(|key| one[key].as_str().unwrap());
        let rule = rule.rsplit('/').next().unwrap();
        format!("{path}:{}: {rule}", one["line"])
    });
    let found: BTreeSet<String> = found.collect();
    let passed: Vec<&String> = planted.difference(&found).collect();
    let other: Vec<&String> = found.difference(&planted).collect();
    assert_eq!(
        (said.exit, passed, other),
        (Some(1), Vec::new(), Vec::new()),
        "on the left are the exit, the planted faults that no check refuses now, and the findings that nothing planted"
    );
}
