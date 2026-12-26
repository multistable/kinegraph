// SPDX-License-Identifier: Apache-2.0
//! What is judged of the whole repository: what its workspace depends on, its workflows, the licence of each file, the secrets in a change, and the advisories where a change moves what they read. Each is run as the repository runs it, over faults that are planted.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde_json::Value;

use crate::tree::{Tree, read};
use crate::workflow::{held, ran, steps};

/// What the workspace depends on is held to `deny.toml`.
///
/// Scenario: the repository's own check and policy read a workspace of which one crate takes a supplier's, under the GPL, and one from a git repository.
///
/// Expected behavior:
/// - the supplier, its licence and the git repository are each refused, by the crate's name;
/// - so is each licence of the list that no crate there carries, and nothing else is.
#[test]
fn a_dependency_is_held_to_the_policy() {
    let members = read("members.toml");
    let (_, check) = members
        .split_once("\n[member.crates.check.dependencies]\n")
        .unwrap();
    let (check, _) = check.split_once("\n\n").unwrap();
    let tree = Tree::new(
        "dependencies",
        &format!("[member.one]\nholds = \"\"\n[member.one.check.dependencies]\n{check}\n"),
    );
    tree.pinned("cargo-deny");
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
        "cargo-deny/license-not-encountered 0BSD",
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
    tree.pinned("zizmor");
    tree.pinned("uv");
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

/// The lock file that each tool of the advisories reads, in the folder that `--dir` or `--directory` gives it, or else in the root.
const LOCKS: [(&str, &str); 3] = [
    ("cargo-deny", "Cargo.lock"),
    ("pnpm", "pnpm-lock.yaml"),
    ("uv", "uv.lock"),
];

/// Returns each file that `command` reads, by its path: its tool's lock file, and the policy that `--config` names.
fn reads(command: &str) -> Vec<String> {
    let words: Vec<&str> = command.split_whitespace().collect();
    let after = |flag: &str| {
        let at = words.iter().position(|word| *word == flag)?;
        Some(words[at + 1].to_owned())
    };
    let (_, lock) = LOCKS
        .iter()
        .find(|(tool, _)| words.first() == Some(tool))
        .unwrap_or_else(|| panic!("no lock file is known for the tool of `{command}`"));
    let folder = after("--dir").or_else(|| after("--directory"));
    let lock = folder.map_or_else(|| (*lock).to_owned(), |folder| format!("{folder}/{lock}"));
    [Some(lock), after("--config")]
        .into_iter()
        .flatten()
        .collect()
}

/// Returns the commands of the step's script `script`, each without what follows its `||`.
fn commands(script: &str) -> Vec<&str> {
    let (_, commands) = script.split_once("status=0\n").unwrap();
    commands
        .lines()
        .map(str::trim)
        .take_while(|command| !command.starts_with("exit "))
        .map(|command| {
            command
                .split_once(" || ")
                .map_or(command, |(alone, _)| alone)
        })
        .collect()
}

/// Returns the command of each step of the job `advisories` of `daily`, the text of `daily.yml`, that runs one line, in their order.
fn each_day(daily: &str) -> Vec<&str> {
    let job = steps(daily, "advisories");
    job.iter()
        .filter_map(|step| {
            let (_, run) = step.split_once("\n        run: ")?;
            run.lines().next().filter(|run| *run != "|")
        })
        .collect()
}

/// Writes each of `files` in `tree` and commits them, tagged `base`; then commits a change to each alone over `base`, tagged `moved-<its place in files>`.
fn moved(tree: &Tree, files: &[&str]) {
    let mut script = String::from(
        "git init --quiet\ngit add .\ngit commit --quiet --message=base\ngit tag base\n",
    );
    for (at, file) in files.iter().enumerate() {
        tree.write(file, "one\n");
        write!(
            script,
            "git checkout --quiet --detach base\necho two >> {file}\n\
             git commit --quiet --all --message=moved\ngit tag moved-{at}\n"
        )
        .unwrap();
    }
    let committed = ran(tree, "A=1", &script);
    assert_eq!(committed.exit, Some(0), "{}", committed.err);
}

/// The advisories are read on a pull request that moves a file that their commands read, each command whatever another found, and on no other.
///
/// Scenario: the step's condition and base are read, and its commands are laid beside those of the job `advisories` of `daily.yml`; then, in a repository of the test's own, with a stand-in for each command of the job's own step that says it ran, the step reads a change to each file that a command reads, its lock file or the policy given to cargo-deny; a change to another file, against its base and then against a base that is no commit; and a change to a lock file where each command fails in turn.
///
/// Expected behavior:
/// - the step runs on a pull request alone, and takes its base from the pull request;
/// - the step's commands are that job's, word for word and in its order;
/// - a change to each of those files, which the step compares with its base, runs every command, and the step ends well;
/// - a change to another file prints the step's one line, runs none, and the step ends well;
/// - a base that is no commit runs every command;
/// - where one command fails, each other runs too, and the step ends badly.
#[test]
fn the_advisories_are_read_where_a_change_moves_what_they_read() {
    let workflow = held("workflows/ci.yml");
    let scans = steps(&workflow, "scans");
    let step = scans
        .iter()
        .find(|step| step.contains("\n        id: advisories\n"))
        .unwrap();
    assert!(step.contains("\n        if: github.event_name == 'pull_request'\n"));
    assert!(step.contains("\n          BASE: ${{ github.event.pull_request.base.sha }}\n"));
    let (_, script) = step.split_once("run: |\n").unwrap();
    let (_, line) = script.split_once("echo \"").unwrap();
    let (line, _) = line.split_once("\"\n").unwrap();
    let commands = commands(script);
    let daily = held("workflows/daily.yml");
    let each_day = each_day(&daily);
    assert_eq!(
        commands, each_day,
        "the step's commands are not daily.yml's"
    );
    let paths: BTreeSet<String> = commands.iter().flat_map(|command| reads(command)).collect();

    let tree = Tree::new("advisories", "");
    let stand_in =
        "#!/bin/sh\nsaid=\"${0##*/} $*\"\necho \"ran: $said\"\n[ \"$said\" != \"$FAIL\" ]\n";
    for command in &commands {
        tree.write(command.split_whitespace().next().unwrap(), stand_in);
    }
    tree.write(".gitignore", "/case.sh\n");
    // The last is the other file, which no command reads.
    let files: Vec<&str> = paths
        .iter()
        .map(String::as_str)
        .chain(["README.md"])
        .collect();
    moved(&tree, &files);
    let base = "$(git rev-parse base)";
    let run = |at: usize, base: &str, fail: &str| {
        let given = format!("BASE={base} FAIL='{fail}'");
        ran(
            &tree,
            &given,
            &format!("git checkout --quiet --detach moved-{at}\n{script}"),
        )
    };
    let every: String = commands
        .iter()
        .map(|command| ["ran: ", command, "\n"].concat())
        .collect();

    for (at, path) in paths.iter().enumerate() {
        let read = run(at, base, "");
        assert_eq!(
            (read.exit, read.out.as_str()),
            (Some(0), every.as_str()),
            "{path}: {}",
            read.err
        );
    }
    let other = run(paths.len(), base, "");
    assert_eq!(
        (other.exit, other.out),
        (Some(0), format!("{line}\n")),
        "{}",
        other.err
    );
    let unknown = run(paths.len(), &"0".repeat(40), "");
    assert_eq!(
        (unknown.exit, unknown.out.as_str()),
        (Some(0), every.as_str()),
        "{}",
        unknown.err
    );
    for command in &commands {
        let failed = run(0, base, command);
        assert_eq!(failed.out, every, "{command}: {}", failed.err);
        assert_ne!(failed.exit, Some(0), "{command}");
    }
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
    tree.pinned("betterleaks");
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
    tree.pinned("betterleaks");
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
