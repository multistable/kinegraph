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
        "cargo-deny/license-not-encountered BSD-3-Clause",
        "cargo-deny/license-not-encountered ISC",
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

/// The secret scan reads each commit of the change, its files and its message, with no waiver honoured, and names what it finds by its rule and commit alone.
///
/// Scenario: in a repository of the test's own, the job's own step reads a change whose first commit adds a file named by a token, holding another beside a waiver mark, and holds a third in its message, and whose second takes the file out; then a change whose first commit holds two tokens on one line of its message, and whose second holds none. Each token is made for the run.
///
/// Expected behavior:
/// - the step takes the base of the change from the event, a pull request's base or the commit before a push;
/// - each run fails, and names the rule and the commit, of the files or of the message, and not the other;
/// - no 8 characters of any token are said.
#[test]
fn a_secret_in_a_change_is_found() {
    let workflow = held("workflows/ci.yml");
    let steps = steps(&workflow, "scans");
    let step = steps
        .iter()
        .find(|step| step.contains("\n        id: secrets\n"))
        .unwrap();
    let base =
        "\n          BASE: ${{ github.event.pull_request.base.sha || github.event.before }}\n";
    assert!(step.contains(base));
    let (_, script) = step.split_once("run: |\n").unwrap();

    let tree = Tree::new("secrets", "");
    pinned(&tree, "betterleaks");
    tree.write(".github/betterleaks.toml", &held("betterleaks.toml"));
    tree.write(".github/secrets-canary.sh", &held("secrets-canary.sh"));
    tree.write(".gitignore", "/betterleaks\n/target/\n/*.sh\n");
    let names = ["name", "file", "message", "one", "two"];
    // Tokens as the canary makes them: random, at the scanner's entropy, and in no file of this repository.
    tree.write(
        "make.sh",
        &format!(
            "set -e\nchmod u+x .github/secrets-canary.sh\ngit init --quiet\ngit add .\ngit commit --quiet --message=base\ngit tag base\nmkdir target\n\
             for name in {}; do echo ghp_$(openssl rand -base64 96 | tr -dc A-Za-z0-9 | head -c 36) > target/$name; done\n\
             t() {{ cat target/$1; }}\n\
             echo \"token = '$(t file)' # gitleaks:allow\" > \"$(t name)\"\n\
             git add .\ngit commit --quiet --message=\"the token: $(t message)\"\ngit tag files\n\
             git rm --quiet \"$(t name)\"\ngit commit --quiet --message=taken-out\ngit tag file\n\
             git commit --quiet --allow-empty --message=\"the tokens: $(t one) $(t two)\"\ngit tag message\n\
             git commit --quiet --allow-empty --message=none\n",
            names.join(" ")
        ),
    );
    tree.write(
        "scan.sh",
        &format!("set -e\nexport RUNNER_TEMP=$PWD/target/runner BASE=$(git rev-parse $1)\nrm -rf $RUNNER_TEMP\nmkdir -p $RUNNER_TEMP\n{script}"),
    );
    let made = tree.run("bash make.sh");
    assert_eq!(made.exit, Some(0), "{}", made.err);
    let tokens = names.map(|name| tree.read(&format!("target/{name}")));
    let unsaid = |said: &str| {
        tokens.iter().all(|token| {
            let mut eights = token.trim().as_bytes().windows(8);
            eights.all(|eight| !said.as_bytes().windows(8).any(|there| there == eight))
        })
    };
    let commit = |tag: &str| {
        tree.run(&format!("git rev-parse {tag}"))
            .out
            .trim()
            .to_owned()
    };

    let files = tree.run("bash scan.sh base");
    assert_eq!(files.exit, Some(1), "{}", files.err);
    let in_commit = format!("github-pat, in the commit {}\n", commit("files"));
    assert!(
        files.out.ends_with(&in_commit) && !files.out.contains("message of"),
        "{}",
        files.out
    );
    assert!(unsaid(&files.out) && unsaid(&files.err));

    let message = tree.run("bash scan.sh file");
    assert_eq!(message.exit, Some(1), "{}", message.err);
    let in_message = format!(
        "github-pat, in the message of the commit {}\n",
        commit("message")
    );
    assert!(
        message.out.ends_with(&in_message.repeat(2)),
        "{}",
        message.out
    );
    assert!(unsaid(&message.out) && unsaid(&message.err));
}
