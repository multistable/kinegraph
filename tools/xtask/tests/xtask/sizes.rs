// SPDX-License-Identifier: Apache-2.0
//! The size rule of Python against the paths that it passes by: the files that a generator writes from a published schema, which `tools/xtask/rules/file-size.python.yml` names, and no other. It is run as the repository runs it, by the pinned ast-grep with the repository's own settings.

use std::collections::BTreeSet;

use crate::tree::Tree;

/// The model files that the rule passes by, from the repository's root.
const PASSED: [&str; 6] = [
    "python/kinegraph/src/kinegraph/describe.py",
    "python/kinegraph/src/kinegraph/problem.py",
    "python/kinegraph/src/kinegraph/runs/calls.py",
    "python/kinegraph/src/kinegraph/graphs/manifest.py",
    "python/kinegraph/src/kinegraph/runs/start.py",
    "python/kinegraph/src/kinegraph/runs/read.py",
];

/// A Python file at a path that the rule does not name, beside the six.
const HELD: &str = "python/kinegraph/src/kinegraph/runs/sized.py";

/// A Python file past 500 lines is refused by the size rule, but at a path of a generated model.
///
/// Scenario: in a copy of this repository, a Python file of 600 lines is written at each of the six paths that the rule passes by, and at a seventh in the same package; the pinned ast-grep scans `python` with the size rule alone.
///
/// Expected behavior:
/// - the scan refuses the file at the seventh path, as the size rule;
/// - it refuses none of the six.
#[test]
fn a_generated_model_file_is_passed_by_and_any_other_python_file_is_held_to_its_size() {
    let tree = Tree::copy("sizes");
    let tools = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tools/bin");
    tree.run(&format!("ln -sf {tools}/ast-grep ast-grep"));
    let text = format!(
        "# SPDX-License-Identifier: Apache-2.0\n\"\"\"A file of 600 lines.\"\"\"\n{}",
        "WORDS = 1\n".repeat(598)
    );
    for path in PASSED.iter().chain([&HELD]) {
        tree.write(path, &text);
    }

    let said = tree.run("ast-grep scan --filter ^file-size\\.python$ --format github python");

    let refused: BTreeSet<&str> = (said.out.lines())
        .filter(|line| line.contains("title=file-size.python"))
        .filter_map(|line| line.split_once("file=")?.1.split(',').next())
        .collect();
    assert_eq!(
        (said.exit, refused),
        (Some(1), BTreeSet::from([HELD])),
        "{}{}",
        said.out,
        said.err
    );
}
