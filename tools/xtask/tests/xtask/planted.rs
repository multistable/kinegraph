// SPDX-License-Identifier: Apache-2.0
//! The planted faults: the real tools, with the repository's own settings and the commands of its `members.toml`, over files that each hold one fault.
//!
//! `planted/<language>/<rule>/` holds such a file, for a rule that a tool's settings switch on. The fault is on the line after the comment that opens with `The fault: `, and on the first line where no comment does. No check of a member reads that folder, so no fault in it is one of the repository's.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::tree::Tree;

/// Where a language's faults are put: the language, a member that is written in it, a folder of that member's code, and the rules that this member alone is not held to.
const PLACES: [(&str, &str, &str, &[&str]); 2] = [
    ("typescript", "typescript", "typescript/kinegraph/src", &[]),
    // Nothing reads the page's declarations, so its exports need not state their types.
    ("typescript", "ui", "ui/app/src", &["TS9010"]),
];

/// Each planted fault is refused at its line, by the rule that its folder is named for and by no other.
///
/// Scenario: in a copy of this repository, as it stands, the faults of a language are put beside the code of each member that is written in it, and the member's checks that are no test run.
///
/// Expected behavior:
/// - the run exits 1, and no tool fails;
/// - its findings are the planted ones, each with its rule, its file and its line, and nothing else. So a setting that is loosened, a check that is dropped and a fault in the copied code each fail here.
#[test]
fn each_planted_fault_is_refused_by_its_own_rule_alone() {
    let tree = Tree::copy("planted");
    for (language, member, folder, beyond) in PLACES {
        tree.run(&format!(
            "cp -R tools/xtask/planted/{language} {folder}/planted"
        ));
        let files = tree.run(&format!("find {folder}/planted -type f")).out;
        let planted = files.lines().filter_map(|path| {
            let rule = path.rsplit('/').nth(1).unwrap();
            let text = tree.read(path);
            let said = text.lines().position(|line| line.contains("The fault: "));
            let line = said.map_or(1, |above| above + 2);
            (!beyond.contains(&rule)).then(|| format!("{path}:{line}: {rule}"))
        });
        let planted: BTreeSet<String> = planted.collect();

        let said = tree.xtask(&format!("verify --fast --member {member} --format json"));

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
}
