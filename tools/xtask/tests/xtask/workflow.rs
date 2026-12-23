// SPDX-License-Identifier: Apache-2.0
//! What CI does beside judging: what it keeps for later runs, how it asks a registry, what a red job says, and how long a run took.

use crate::tree::{Said, Tree};

/// Returns the text of a file of this repository, by its path under `.github/`.
pub(crate) fn held(path: &str) -> String {
    let github = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github");
    std::fs::read_to_string(github.join(path)).unwrap()
}

/// Returns the steps of the job `job`, each as its lines stand.
pub(crate) fn steps<'a>(workflow: &'a str, job: &str) -> Vec<&'a str> {
    let (_, rest) = workflow.split_once(&format!("\n  {job}:\n")).unwrap();
    let (_, rest) = rest.split_once("\n    steps:\n").unwrap();
    // A script may hold an empty line, so the job ends where a line stands at two spaces.
    let ends = rest.match_indices("\n  ").map(|(at, _)| at);
    let mut ends = ends.filter(|at| !rest.split_at(at + 3).1.starts_with(' '));
    let job = ends.next().map_or(rest, |at| rest.split_at(at).0);
    job.split("      - ").skip(1).collect()
}

/// Runs `script` in `tree`, with `given` set before it, and the programs of the tree's root found first.
pub(crate) fn ran(tree: &Tree, given: &str, script: &str) -> Said {
    tree.write("case.sh", &format!("set -e\nexport {given}\n{script}"));
    tree.run("chmod -R u+x .");
    tree.run("bash case.sh")
}

/// The tools' cache is written from `main` alone, so that no pull request leaves there what a later run would use.
///
/// Scenario: the workflow `ci.yml` and the action `tools` are read.
///
/// Expected behavior:
/// - no step takes the action that both reads and writes a cache;
/// - the action `tools` only reads, and the one step that writes does so on `main` alone.
#[test]
fn the_cache_is_written_from_main_alone() {
    let (workflow, action) = (held("workflows/ci.yml"), held("actions/tools/action.yml"));
    assert!(!format!("{workflow}{action}").contains("actions/cache@"));
    assert!(action.contains("actions/cache/restore@") && !action.contains("actions/cache/save@"));
    assert_eq!(workflow.matches("actions/cache/save@").count(), 1);
    let members = steps(&workflow, "members");
    let keeps = members
        .iter()
        .find(|step| step.contains("actions/cache/save@"));
    let only = "\n        if: ${{ github.ref == 'refs/heads/main' && steps.tools.outputs.hit != 'true' }}\n";
    assert!(keeps.unwrap().contains(only));
}

/// The commands that this test holds to their three tries: they ask a registry for what a run needs, judge nothing, and are safe to run again.
const FETCHES: [&str; 2] = ["docker pull ", "packaging/package.py image-fetch"];

/// Returns each line of `workflow` that runs a command of `FETCHES`, each with whether `.github/thrice.sh` runs it.
fn fetches(workflow: &str) -> Vec<(&str, bool)> {
    let code = workflow.lines().map(str::trim);
    let code = code.filter(|line| !line.starts_with('#'));
    let fetching = code.filter(|line| FETCHES.iter().any(|fetch| line.contains(fetch)));
    let tried = |line: &str| {
        line.trim_start_matches("run: ")
            .starts_with(".github/thrice.sh ")
    };
    fetching.map(|line| (line, tried(line))).collect()
}

/// A command that asks a registry is run up to three times, and no more once it succeeded.
///
/// Scenario: `ci.yml` and `release.yml` are read, and then `ci.yml` with the tries taken off the line that makes the image's builder; a pull fails twice and then succeeds, and another fails each time.
///
/// Expected behavior:
/// - each line of both that runs `docker pull` or `package.py image-fetch` runs it by `.github/thrice.sh`: in `ci.yml` the pull of the cluster's images and the image's fetch, in `release.yml` the image's fetch and the pull of Alpine;
/// - the line that lost its tries is found;
/// - the first pull ends well after three tries, with a warning for each that failed;
/// - the second ends as its last try did, after three.
#[test]
fn a_pull_is_tried_three_times() {
    let (ci, release) = (held("workflows/ci.yml"), held("workflows/release.yml"));
    let tried = |workflow: &str| fetches(workflow).iter().filter(|(_, tried)| *tried).count();
    assert_eq!((tried(&ci), tried(&release)), (2, 2));
    for workflow in [&ci, &release] {
        let untried: Vec<_> = fetches(workflow)
            .into_iter()
            .filter(|(_, tried)| !tried)
            .collect();
        assert!(untried.is_empty(), "{untried:?}");
    }
    let fetch = "python3 -I packaging/package.py image-fetch";
    let bare = ci.replace(&format!(".github/thrice.sh {fetch}"), fetch);
    assert_eq!(fetches(&bare).iter().filter(|(_, tried)| !tried).count(), 1);

    let tree = Tree::new("thrice", "");
    tree.write("thrice.sh", &held("thrice.sh"));
    tree.write("sleep", "#!/bin/sh\n");
    tree.write(
        "pull",
        "#!/bin/sh\necho try >> $1\n[ $(wc -l < $1) -ge $2 ] || exit 7\n",
    );
    let said = ran(&tree, "A=1", "thrice.sh pull second-last 3");
    assert_eq!((said.exit, said.out.lines().count()), (Some(0), 2));
    assert!(
        said.out
            .starts_with("::warning title=try 1 of 3 failed::pull ")
    );
    assert_eq!(tree.read("second-last"), "try\ntry\ntry\n");

    let said = ran(&tree, "A=1", "thrice.sh pull never 9");
    assert_eq!((said.exit, said.out.lines().count()), (Some(7), 3));
    assert_eq!(tree.read("never"), "try\ntry\ntry\n");
    ran(&tree, "A=1", "thrice.sh pull at-once 1");
    assert_eq!(tree.read("at-once"), "try\n");
}

/// A red job of shell steps says which step failed, and what to read.
///
/// Scenario: the jobs `scans`, `bundle`, `program` and `cluster` are read; then what they run to say it is given a failed step, and then none.
///
/// Expected behavior:
/// - each step that runs a script, before the one that says it, has an id, and the job has a line for that id;
/// - of a failed step, the annotation and the summary hold its id and its line, and no other step's;
/// - where no step with an id failed, they name an action's step.
#[test]
fn a_red_job_says_what_to_read() {
    let jobs = [
        ("workflows/ci.yml", "scans"),
        ("workflows/ci.yml", "bundle"),
        ("workflows/ci.yml", "program"),
        ("workflows/ci.yml", "cluster"),
        ("workflows/daily.yml", "advisories"),
        ("workflows/daily.yml", "rules"),
    ];
    for (file, job) in jobs {
        let workflow = held(file);
        let steps = steps(&workflow, job);
        let says = steps
            .iter()
            .position(|step| step.contains("what-to-read.sh"));
        let (before, says) = steps.split_at(says.unwrap());
        assert!(says[0].contains("\n        if: failure()\n"), "{job}");
        for step in before
            .iter()
            .filter(|step| step.contains("\n        run: "))
        {
            let id = step
                .lines()
                .find_map(|line| line.trim().strip_prefix("id: "));
            let line = format!("\n          {}: ", id.unwrap_or(step));
            assert!(says[0].contains(&line), "{job}: {line}");
        }
    }

    let tree = Tree::new("what-to-read", "");
    tree.write("what-to-read.sh", &held("what-to-read.sh"));
    let said = |one: &str| {
        let steps = format!(r#"{{"page":{{"outcome":"{one}"}},"tools":{{"outcome":"success"}}}}"#);
        tree.write("summary", "");
        let given = format!("GITHUB_STEP_SUMMARY=summary STEPS='{steps}'");
        let script = "printf 'tools: its pin.\\npage: its log.\\n' | what-to-read.sh";
        let annotation = ran(&tree, &given, script).out;
        assert_eq!(
            annotation,
            format!("::error title=what to read::{}", tree.read("summary"))
        );
        tree.read("summary")
    };
    assert_eq!(said("failure"), "The step `page` failed. its log.\n");
    assert!(said("success").starts_with("A step that is an action of GitHub's"));
}

/// The run's summary holds each job's time, and a run past its budget warns and fails nothing.
///
/// Scenario: the step of `ci-ok` is given two jobs of 60 s and 90 s that overlap, one skipped and one still running, with a budget that holds the whole, and one that does not; then GitHub gives an answer of another form, and then none.
///
/// Expected behavior:
/// - the summary has each job that ended, with the failed step of the red one, and the whole from the first start to the last end;
/// - only the smaller budget warns, and each time the step ends well;
/// - it ends well too where the answer is none that it can read, or none comes.
#[test]
fn a_slow_run_warns_and_fails_nothing() {
    let workflow = held("workflows/ci.yml");
    let steps = steps(&workflow, "ci-ok");
    let step = steps.first().unwrap();
    let (_, script) = step.split_once("run: |\n").unwrap();
    let tree = Tree::new("times", "");
    let job = |name: &str, result: &str, from: &str, to: &str| {
        format!(
            r#"{{"name":"{name}","conclusion":{result},"started_at":"2026-01-01T00:{from}Z","completed_at":{to},"steps":[{{"name":"Build","conclusion":{result}}}]}}"#
        )
    };
    let jobs = [
        job("b", r#""failure""#, "00:30", r#""2026-01-01T00:02:00Z""#),
        job("a", r#""success""#, "00:00", r#""2026-01-01T00:01:00Z""#),
        job("c", r#""skipped""#, "09:00", r#""2026-01-01T00:09:00Z""#),
        job("ci-ok", "null", "02:01", "null"),
    ];
    tree.write("answer", &format!(r#"{{"jobs":[{}]}}"#, jobs.join(",")));
    tree.write("gh", "#!/bin/sh\ncat answer\n");
    tree.write("timeout", "#!/bin/sh\nshift\nexec \"$@\"\n");
    let said = |budget: u32| {
        tree.write("summary", "");
        let given = format!("GITHUB_STEP_SUMMARY=summary BUDGET={budget}");
        let said = ran(&tree, &given, script);
        assert_eq!(said.exit, Some(0), "{}", said.err);
        said.out
    };
    assert_eq!(said(120), "");
    let summary = tree.read("summary");
    let rows: Vec<&str> = summary.lines().skip(2).collect();
    let whole = [
        "| a | success | 60 |  |",
        "| b | failure | 90 | Build |",
        "",
        "The whole: 120 s",
    ];
    assert_eq!(rows, whole);
    assert!(said(119).starts_with("::warning title=job times::The run took 120 s"));
    tree.write("answer", "{}");
    assert_eq!(said(119), "");
    tree.write("gh", "#!/bin/sh\nexit 1\n");
    assert!(said(119).starts_with("::notice title=job times::GitHub did not say"));
}

/// The daily job holds the rules of `main` to what the repository expects.
///
/// Scenario: the check reads the rules as GitHub's API gives them, whole, then four times with one of them taken out or changed.
///
/// Expected behavior:
/// - the whole rules pass, and nothing is said;
/// - each time one is missing, the check fails and names that rule alone.
#[test]
fn the_rules_of_main_are_held() {
    let tree = Tree::new("rules", "");
    tree.write("rules.sh", &held("rules.sh"));
    let rules = [
        r#"{"type":"deletion","parameters":null}"#,
        r#"{"type":"non_fast_forward","parameters":null}"#,
        r#"{"type":"required_status_checks","parameters":{"required_status_checks":[{"context":"ci-ok","integration_id":15368}]}}"#,
        r#"{"type":"pull_request","parameters":{"require_code_owner_review":true}}"#,
    ];
    let checked = |rules: &[String]| {
        tree.write("rules.json", &format!("[{}]", rules.join(",")));
        ran(&tree, "A=1", "sh rules.sh rules.json")
    };
    let whole = rules.map(str::to_owned);
    let said = checked(&whole);
    assert_eq!(
        (said.exit, said.out.as_str()),
        (Some(0), ""),
        "{}",
        said.err
    );

    let other = rules[2].replace("15368", "1");
    for (at, rule) in [
        "deletion",
        "non_fast_forward",
        "required_status_checks",
        "pull_request",
    ]
    .into_iter()
    .enumerate()
    {
        let mut broken = whole.to_vec();
        if rule == "required_status_checks" {
            broken[at].clone_from(&other);
        } else {
            broken.remove(at);
        }
        let said = checked(&broken);
        let named = format!("::error title=rules of main::The rule `{rule}` is not in force:");
        assert_eq!(said.exit, Some(1), "{rule}");
        assert_eq!(said.out.lines().count(), 1, "{rule}: {}", said.out);
        assert!(said.out.starts_with(&named), "{rule}: {}", said.out);
    }
}

/// The release takes the versions of uv, Node and pnpm that the checks run, and nothing from a cache.
///
/// Scenario: `release.yml` is read, and its step `pins` runs over a `tools/xtask/tools.toml` whose rows for each kind of machine pin other versions.
///
/// Expected behavior:
/// - it uses no action `tools`, and gives the actions that install uv and Node the versions that the step read;
/// - the step reads the versions, and pnpm's address and digest, of the rows for this kind of runner.
#[test]
fn the_release_takes_the_checks_pins() {
    let release = held("workflows/release.yml");
    assert!(!release.contains("actions/tools"));
    assert!(release.contains("\n          version: ${{ needs.plan.outputs.uv }}\n"));
    assert!(release.contains("\n          node-version: ${{ needs.plan.outputs.node }}\n"));

    let (_, script) = release.split_once("<<'PY'\n").unwrap();
    let (script, _) = script.split_once("          PY\n").unwrap();
    let lines: Vec<&str> = script
        .lines()
        .map(|line| line.trim_start_matches("          "))
        .collect();
    let row = |name: &str, version: &str, machine: &str| {
        format!(
            "[[tool]]\nname = \"{name}\"\nversion = \"{version}\"\nmachine = \"{machine}\"\nurl = \"https://{name}/{machine}\"\nsha256 = \"{name}-{machine}\"\n"
        )
    };
    let pins = [
        row("uv", "1.0.0", "macos-aarch64"),
        row("uv", "1.0.1", "linux-x86_64"),
        row("node", "2.0.1", "linux-x86_64"),
        row("node", "2.0.0", "macos-aarch64"),
        row("pnpm", "3.0.0", "macos-aarch64"),
        row("pnpm", "3.0.1", "linux-x86_64"),
    ];
    let tree = Tree::new("release-pins", "");
    tree.write("tools/xtask/tools.toml", &pins.concat());
    tree.write("pins.py", &lines.join("\n"));
    let said = tree.run("python3 -I pins.py");
    assert_eq!(said.exit, Some(0), "{}", said.err);
    assert_eq!(
        said.out,
        "uv=1.0.1\nnode=2.0.1\npnpm-url=https://pnpm/linux-x86_64\npnpm-sha256=pnpm-linux-x86_64\n"
    );
}

/// A development build is made for a push to `main` of this repository alone, and its identity reaches no registry's environment.
///
/// Scenario: `release.yml` is read: its trigger and its job `dev`, up to its steps.
///
/// Expected behavior:
/// - it runs for a push to `main`;
/// - the job `dev` runs only for a push to `main` of `multistable/kinegraph`, never for a pull request, a fork or another branch;
/// - it names no environment, so a registry that trusts the workflow in the environment `release` refuses its identity.
#[test]
fn a_development_build_runs_for_a_push_to_main_alone() {
    let release = held("workflows/release.yml");
    assert!(release.contains("\n  push:\n    branches: [main]\n"));

    let (_, dev) = release.split_once("\n  dev:\n").unwrap();
    let (head, _) = dev.split_once("\n    steps:\n").unwrap();
    let condition = head
        .lines()
        .find(|line| line.starts_with("    if: "))
        .unwrap();
    assert_eq!(
        condition,
        "    if: github.event_name == 'push' && github.ref == 'refs/heads/main' && github.repository == 'multistable/kinegraph'"
    );
    assert!(!head.contains("environment"), "{head}");
}

/// Returns each job of `workflow` by its name, with the permissions it holds, each without its comment.
fn permissions(workflow: &str) -> Vec<(String, Vec<String>)> {
    let (_, jobs) = workflow.split_once("\njobs:\n").unwrap();
    let mut held: Vec<(String, Vec<String>)> = Vec::new();
    let mut within = false;
    for line in jobs.lines() {
        let job = line.strip_prefix("  ").and_then(|l| l.strip_suffix(':'));
        if let Some(name) = job.filter(|name| !name.starts_with([' ', '#'])) {
            held.push((name.to_owned(), Vec::new()));
            within = false;
        } else if line == "    permissions:" {
            within = true;
        } else if within && line.starts_with("      ") && !line.starts_with("       ") {
            let permission = line.trim().split(" #").next().unwrap().to_owned();
            held.last_mut().unwrap().1.push(permission);
        } else {
            within = false;
        }
    }
    held
}

/// Only the development build and the publishing jobs may write, and each holds exactly what it needs.
///
/// Scenario: `release.yml` is read, and the permissions of each of its jobs listed.
///
/// Expected behavior:
/// - every other job, each of which a pull request runs, reads the repository and nothing else;
/// - `dev` writes the repository's releases, its package and its attestations, and signs with the run's identity;
/// - each publishing job reads the environment `release`, and writes only where its registry takes it: npm and `PyPI` by the run's identity, the image to the package, the release to the repository.
#[test]
fn only_the_development_build_and_the_publishing_jobs_write() {
    let jobs = permissions(&held("workflows/release.yml"));
    assert!(jobs.len() > 5, "{jobs:?}");
    for (job, held) in jobs {
        let wanted: &[&str] = match job.as_str() {
            "dev" => &[
                "contents: write",
                "packages: write",
                "id-token: write",
                "attestations: write",
            ],
            "publish-npm" | "publish-pypi" => {
                &["contents: read", "actions: read", "id-token: write"]
            }
            "publish-image" => &["contents: read", "actions: read", "packages: write"],
            "publish-github" => &["contents: write", "actions: read"],
            _ => &["contents: read"],
        };
        assert_eq!(held, wanted, "{job}");
    }
}

/// The development build hands on only the files of its own run, each checked first.
///
/// Scenario: the steps of the job `dev` in `release.yml` are read in order.
///
/// Expected behavior:
/// - no step of `dev`, nor the job, goes on past a failure;
/// - a step checks every file against the run's `SHA256SUMS` before every step that sends something out: an attestation, a push of the image, or the pre-release.
#[test]
fn the_development_build_checks_each_file_before_anything_leaves() {
    let release = held("workflows/release.yml");
    let (_, dev) = release.split_once("\n  dev:\n").unwrap();
    assert!(!dev.contains("continue-on-error"), "{dev}");

    let steps = steps(&release, "dev");
    let checked = steps.iter().position(|step| {
        step.contains("\n          python3 -I packaging/package.py sums --check sums/SHA256SUMS artefacts/*\n")
    });
    let Some(checked) = checked else {
        panic!("no step of `dev` checks the files against `SHA256SUMS`")
    };
    let sends = ["uses: actions/attest@", "skopeo ", "gh release "];
    let leaving: Vec<usize> = (0..steps.len())
        .filter(|at| sends.iter().any(|send| steps[*at].contains(send)))
        .collect();
    assert_ne!(leaving, Vec::<usize>::new());
    assert!(
        leaving.iter().all(|at| *at > checked),
        "{checked} {leaving:?}"
    );
}

/// The one step that holds perch's key, as it stands in `semantic.yml`.
const PERCH_STEP: &str = r#"name: Ask the rules of the change's code
        env:
          BASE: ${{ github.event.pull_request.base.sha }}
          PERCH_API_KEY: ${{ secrets.PERCH_API_KEY }}
          PERCH_BASE_URL: https://api.typesafe.ai/v1/systemone
        run: |
          export HOME="$RUNNER_TEMP/home"
          mkdir "$HOME"
          node .perch/node_modules/@lakeday/perch/bin/perch.mjs scan --since "$BASE" --filter type=lint --out "$RUNNER_TEMP/perch"
"#;

/// perch's key reaches the one step that runs perch, and only on a pull request from the repository itself.
///
/// Scenario: the workflow `semantic.yml` is read: its trigger, its permissions, its job's condition and each of its steps.
///
/// Expected behavior:
/// - it starts on a pull request alone, opened, pushed to or reopened, and on no other event;
/// - the workflow holds no permission, and the job reads the repository and nothing else;
/// - the job runs only when the pull request's head is this repository, and not Dependabot's;
/// - the workflow names a secret once, `PERCH_API_KEY`, in the one step that runs perch, which stands exactly as written: it sends to the one endpoint and hands the key to no later step.
#[test]
fn perch_s_key_reaches_one_step_of_the_repository_s_own_pull_requests() {
    let workflow = held("workflows/semantic.yml");
    let (_, on) = workflow.split_once("\non:\n").unwrap();
    let (on, _) = on.split_once("\npermissions:").unwrap();
    assert_eq!(
        on,
        "  pull_request:\n    types: [opened, synchronize, reopened]\n"
    );
    assert_eq!(workflow.matches("permissions:").count(), 2);
    assert!(workflow.contains("\npermissions: {}\n"));

    let guard = "\n    if: ${{ github.event.pull_request.head.repo.full_name == github.repository && github.event.pull_request.user.login != 'dependabot[bot]' }}\n";
    let (_, job) = workflow.split_once("\n  semantic:\n").unwrap();
    let (head, _) = job.split_once("\n    steps:\n").unwrap();
    assert!(format!("\n{head}\n").contains(guard), "{head}");
    let (_, granted) = head.split_once("\n    permissions:\n").unwrap();
    assert_eq!(granted, "      contents: read");

    assert_eq!(workflow.matches("secrets").count(), 1);
    let named: Vec<&str> = steps(&workflow, "semantic")
        .into_iter()
        .filter(|step| step.contains("secrets"))
        .collect();
    assert_eq!(named.len(), 1);
    assert_eq!(named[0], PERCH_STEP);
}
