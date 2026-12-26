// SPDX-License-Identifier: Apache-2.0
//! The size rule of Python against the paths that it passes by, which `tools/xtask/rules/file-size.python.yml` lists under `ignores:`: each is one plain path from the repository's root, with no glob, so that a file is passed by under its own name or not at all, and they are the files that the generator writes from a published schema, as `python/pyproject.toml` sets it, and no file written by hand. The rule is run by the pinned ast-grep with the repository's own settings, by the command of the check `rules` of `python` in `members.toml`.

use std::collections::BTreeSet;

use crate::tree::{Tree, read, repository};

/// A Python file at a path that the rule does not pass by, in the package of the models.
const HELD: &str = "python/kinegraph/src/kinegraph/formats/runs/sized.py";

/// What an entry of the rule's `ignores:` is.
const ENTRY: &str = "an entry is `  - ` and one plain path from the repository's root, of ASCII letters, digits and `_./-`, with no glob, no quotes and no comment";

/// Returns the paths that the rule passes by, from the repository's root: each line after its `ignores:` that is blank or opens with a space, each of which is to be an entry.
fn passed() -> BTreeSet<String> {
    let rule = read("tools/xtask/rules/file-size.python.yml");
    let listed = rule.lines().skip_while(|line| *line != "ignores:").skip(1);
    let listed = listed.take_while(|line| line.is_empty() || line.starts_with(' '));
    let plain = |path: &&str| {
        let allowed = |one: char| one.is_ascii_alphanumeric() || "_./-".contains(one);
        !path.is_empty() && path.chars().all(allowed)
    };
    let entry = |line: &str| {
        let path = line.strip_prefix("  - ").filter(plain);
        let path =
            path.unwrap_or_else(|| panic!("the line {line:?} of `ignores:` is no entry: {ENTRY}"));
        path.to_owned()
    };
    listed.map(entry).collect()
}

/// Returns the files that the generator writes, from the repository's root: the `output` of its settings and of each of its profiles, each under `python/`.
fn generated() -> BTreeSet<String> {
    let settings: toml::Table = read("python/pyproject.toml").parse().unwrap();
    let generator = &settings["tool"]["datamodel-codegen"];
    let profiles = generator["profiles"].as_table().unwrap().values();
    let written = std::iter::once(generator).chain(profiles);
    let written = written.map(|one| format!("python/{}", one["output"].as_str().unwrap()));
    written.collect()
}

/// The size rule passes by every file that the generator writes, each by one plain path, and no file written by hand, and holds any other Python file to its size.
///
/// Scenario: the rule's entries are read from its file, and the files that the generator writes from `python/pyproject.toml`; then, in a copy of this repository, a Python file of 600 lines is written at each entry and at another path in the same package, and the check `rules` of `python` is run as `members.toml` gives it, with the size rule alone.
///
/// Expected behavior:
/// - each entry is one plain path, with no glob;
/// - every file that the generator writes is among the rule's entries;
/// - every entry is a file that the generator writes, or names a path that holds no file;
/// - the scan exits 1 and refuses the file at the other path alone, as the size rule;
/// - it refuses no other file: none at the rule's entries, and none elsewhere in `python/`.
#[test]
fn a_generated_model_file_is_passed_by_and_any_other_python_file_is_held_to_its_size() {
    let (passed, generated) = (passed(), generated());
    let tree = Tree::copy("sizes");
    tree.pinned("ast-grep");
    let text = format!(
        "\"\"\"A file of 600 lines.\"\"\"\n{}",
        "WORDS = 1\n".repeat(599)
    );
    for path in passed.iter().map(String::as_str).chain([HELD]) {
        tree.write(path, &text);
    }
    let members: toml::Table = read("members.toml").parse().unwrap();
    let run = members["member"]["python"]["check"]["rules"]["run"].as_str();
    let paths = run.unwrap().strip_prefix("ast-grep scan ");
    let paths = paths.expect("the check `rules` of `python` in `members.toml` runs `ast-grep scan`, and this test reads its command: say here how it runs the rules, where it runs them otherwise");

    let said = tree.run(&format!(
        "ast-grep scan --filter ^file-size\\.python$ {paths}"
    ));

    let unpassed: Vec<&String> = generated.difference(&passed).collect();
    let by_hand = passed.difference(&generated);
    let by_hand: Vec<&String> = by_hand
        .filter(|path| repository().join(path).exists())
        .collect();
    assert_eq!(
        (unpassed, by_hand),
        (Vec::new(), Vec::new()),
        "on the left are the files that the generator writes and the rule does not pass by, and the files that the rule passes by and the generator does not write, which hold a file"
    );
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
