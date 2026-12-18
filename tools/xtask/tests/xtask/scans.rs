// SPDX-License-Identifier: Apache-2.0
//! What is judged of the whole repository: what its workspace depends on, its workflows, the licence of each file, and the secrets in a change. Each is run as the repository runs it, over faults that are planted.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::tree::Tree;
use crate::workflow::{held, ran, steps};

/// Puts this checkout's pinned `tool` in the root of `tree`.
fn pinned(tree: &Tree, tool: &str) {
    let tools = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tools/bin");
    tree.run(&format!("ln -s {tools}/{tool} {tool}"));
}

/// What the workspace depends on is held to `deny.toml`.
///
/// Scenario: the repository's own check and policy read a workspace of which one crate takes a supplier's, under the GPL, and one from a git repository.
///
/// Expected behavior:
/// - the supplier, its licence and the git repository are each refused, by the crate's name;
/// - so is each licence of the list that no crate there carries, and nothing else is.
#[test]
fn a_dependency_is_held_to_the_policy() {
    let repository = format!("{}/../..", env!("CARGO_MANIFEST_DIR"));
    let read = |path: &str| std::fs::read_to_string(format!("{repository}/{path}")).unwrap();
    let members = read("members.toml");
    let (_, check) = members
        .split_once("\n[member.crates.check.dependencies]\n")
        .unwrap();
    let (check, _) = check.split_once("\n\n").unwrap();
    let tree = Tree::new(
        "dependencies",
        &format!("[member.one]\nholds = \"\"\n[member.one.check.dependencies]\n{check}\n"),
    );
    pinned(&tree, "cargo-deny");
    tree.write("deny.toml", &read("deny.toml"));
    tree.write(
        "Cargo.toml",
        "[workspace]\nresolver = \"3\"\nmembers = [\"one\", \"two\"]\n",
    );
    let crates = [
        (
            "one",
            "one",
            "Apache-2.0",
            "rusqlite = { path = \"../two\" }\nthree = { git = \"file://{root}/three\" }",
        ),
        ("two", "rusqlite", "GPL-3.0-only", ""),
        ("three", "three", "MIT", ""),
    ];
    for (folder, name, licence, takes) in crates {
        let package =
            format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\nedition = \"2024\"");
        let manifest = format!("{package}\nlicense = \"{licence}\"\n[dependencies]\n{takes}\n");
        tree.write(&format!("{folder}/Cargo.toml"), &manifest);
        tree.write(&format!("{folder}/src/lib.rs"), "");
    }
    for line in ["init --quiet", "add .", "commit --quiet --message one"] {
        tree.run(&format!("git -C three {line}"));
    }
    tree.write("home/empty", "");
    // Cargo keeps the git repository in a folder of the test's own.
    let script = format!(
        "cargo generate-lockfile --quiet\n{} verify --format json",
        env!("CARGO_BIN_EXE_xtask")
    );

    let said = ran(&tree, "CARGO_HOME=$PWD/home", &script);

    assert_eq!(said.exit, Some(1), "{}", said.err);
    let found = said.out.lines().map(|line| {
        let one: Value = serde_json::from_str(line).unwrap();
        let [path, rule, message] =
            ["path", "rule", "message"].map(|key| one[key].as_str().unwrap());
        let of = if path == "Cargo.lock" {
            message.split('`').nth(1)
        } else {
            message.split(": ").nth(1)
        };
        format!("{rule} {}", of.unwrap().trim_end_matches('.'))
    });
    let found: BTreeSet<String> = found.collect();
    let expected = [
        "cargo-deny/banned rusqlite 1.0.0",
        "cargo-deny/license-not-encountered MIT-0",
        "cargo-deny/license-not-encountered Unicode-3.0",
        "cargo-deny/license-not-encountered Zlib",
        "cargo-deny/rejected rusqlite 1.0.0",
        "cargo-deny/source-not-allowed three 1.0.0",
    ];
    assert_eq!(found, expected.map(str::to_owned).into());
}

/// The scans of the workflows and of the licences refuse a fault, and nothing else of the repository.
///
/// Scenario: in a copy of this repository, as it stands, the job's own commands run; then again beside a workflow that states no licence, takes an action by its tag, and gives a pull request's title to a shell.
///
/// Expected behavior:
/// - at first, both find nothing;
/// - then the one names the two faults of the workflow, and the other its file, and neither any other.
#[test]
fn each_scan_refuses_its_fault() {
    let workflow = held("workflows/ci.yml");
    let steps = steps(&workflow, "scans");
    let tree = Tree::copy("scans");
    // Git names an ignored folder only beside files that it holds.
    tree.run("git add .");
    pinned(&tree, "zizmor");
    pinned(&tree, "uv");
    let scan = |id: &str| {
        let id = format!("\n        id: {id}\n");
        let step = steps.iter().find(|step| step.contains(&id)).unwrap();
        let (_, script) = step.split_once("run: ").unwrap();
        let script = script.trim_start_matches("|\n");
        // What stands in `target/` is none of the repository's files.
        let given = "set -e\nexport RUNNER_TEMP=$PWD/target/runner\nrm -rf $RUNNER_TEMP";
        tree.write("target/scan.sh", &format!("{given}\n{script}"));
        tree.run("bash target/scan.sh")
    };
    for id in ["workflows", "licences"] {
        let said = scan(id);
        let heard = (said.exit, said.out.as_str());
        assert_eq!(heard, (Some(0), ""), "{id}: {}", said.err);
    }

    let planted = "name: a\non: pull_request\npermissions: {}\njobs:\n  a:\n    name: a\n    runs-on: ubuntu-24.04\n    steps:\n      - uses: docker/login-action@v4\n      - run: echo ${{ github.event.pull_request.title }}\n";
    tree.write(".github/workflows/planted.yml", planted);

    let [workflows, licences] = ["workflows", "licences"].map(scan);
    let title = |line: &str| Some(line.split_once("title=")?.1.split("::").next()?.to_owned());
    let named: BTreeSet<String> = workflows.out.lines().filter_map(title).collect();
    let faults = ["template-injection", "unpinned-uses"].map(str::to_owned);
    assert_eq!(named, faults.into(), "{}", workflows.out);
    assert_ne!(workflows.exit, Some(0));
    let file = ".github/workflows/planted.yml: no license identifier\n";
    assert_eq!((licences.exit, licences.out.as_str()), (Some(1), file));
}

/// The secret scan is trusted only once it found a secret made for the run.
///
/// Scenario: the canary is given the scanner as the job runs it, then one that honours a waiver, one that skips images, and one without the rule for a GitHub token.
///
/// Expected behavior:
/// - the first is trusted, and each other is refused as one that cannot be.
#[test]
fn a_scan_that_misses_its_canary_is_not_trusted() {
    let workflow = held("workflows/ci.yml");
    let (_, strict) = workflow.split_once("strict=(").unwrap();
    let (strict, _) = strict.split_once(")\n").unwrap();
    let tree = Tree::new("canary", "");
    pinned(&tree, "betterleaks");
    tree.write(".github/betterleaks.toml", &held("betterleaks.toml"));
    tree.write("canary.sh", &held("secrets-canary.sh"));
    tree.write("no-waivers/empty", "");
    let trusted = |with: &str| {
        let said = ran(
            &tree,
            "RUNNER_TEMP=$PWD",
            &format!("canary.sh $PWD/canary {with}"),
        );
        assert_eq!(
            said.exit == Some(0),
            !said.out.contains("cannot be trusted"),
            "{}",
            said.err
        );
        said.exit == Some(0)
    };
    assert!(trusted(strict));
    assert!(!trusted(&strict.replace("--ignore-gitleaks-allow", "")));
    assert!(!trusted(
        &strict.replace("--config .github/betterleaks.toml", "")
    ));
    assert!(!trusted(&format!("{strict} --disable-rule github-pat")));
}
