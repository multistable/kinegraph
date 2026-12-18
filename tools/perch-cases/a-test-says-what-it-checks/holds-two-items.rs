// SPDX-License-Identifier: Apache-2.0
// A case of the perch rule `a-test-says-what-it-checks`: holds.
// Why: the scenario is the situation the body sets up, and each of the two items is
// checked by its own assertion.
// No crate holds this file: perch reads it, and nothing builds it.

struct Ran {
    exit: i32,
    err: String,
}

fn check(path: &str) -> Ran {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    if text.contains('\t') {
        return Ran { exit: 1, err: format!("{path}: a tab where spaces are written") };
    }
    Ran { exit: 0, err: String::new() }
}

/// A file with a tab is refused.
///
/// Scenario: a file that holds a tab is checked.
///
/// Expected behavior:
/// - the check exits 1;
/// - it names the file.
#[test]
fn a_file_with_a_tab_is_refused_by_its_name() {
    let path = std::env::temp_dir().join("tabbed.txt");
    std::fs::write(&path, "a\tb\n").unwrap();
    let ran = check(path.to_str().unwrap());
    assert_eq!(ran.exit, 1);
    assert!(ran.err.contains(path.to_str().unwrap()), "{}", ran.err);
}
