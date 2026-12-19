// SPDX-License-Identifier: Apache-2.0
//! The publishing jobs of `release.yml`: when they run, what each asks first, and that no step publishes while the release is dry.

use crate::workflow::{held, steps};

/// The publishing jobs of `release.yml`, in the order that they run.
const PUBLISHING: [&str; 4] = [
    "publish-npm",
    "publish-pypi",
    "publish-image",
    "publish-github",
];

/// Each publishing job runs for a run started by hand on `main` whose version is untagged, asks the gate first, and checks each file before it publishes.
///
/// Scenario: the head and the steps of each publishing job of `release.yml` are read.
///
/// Expected behavior:
/// - it runs behind the environment `release`, for a run started by hand on `main` that finds the version untagged, never for a push or a pull request;
/// - its first step after the checkout is `packaging/gate.py`, and nothing goes on past a failure;
/// - a step checks every file against the run's `SHA256SUMS` before any step that publishes or makes a dry run.
#[test]
fn each_publishing_job_asks_the_gate_first_and_checks_each_file() {
    let release = held("workflows/release.yml");
    for job in PUBLISHING {
        let (_, rest) = release.split_once(&format!("\n  {job}:\n")).unwrap();
        let (head, _) = rest.split_once("\n    steps:\n").unwrap();
        assert!(head.contains("\n    environment: release\n"), "{job}");
        assert!(head.contains("\n    if: github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main' && needs.plan.outputs.untagged == 'true'\n"), "{job}");
        let steps = steps(&release, job);
        assert!(
            steps.iter().all(|step| !step.contains("continue-on-error")),
            "{job}"
        );
        assert!(steps[0].starts_with("uses: actions/checkout@"), "{job}");
        assert!(
            steps[1].ends_with("run: python3 -I packaging/gate.py\n"),
            "{job}: {}",
            steps[1]
        );
        let checked = steps
            .iter()
            .position(|step| {
                step.contains("packaging/package.py sums --check sums/SHA256SUMS artefacts/*")
            })
            .unwrap();
        let first = steps
            .iter()
            .position(|step| step.contains("if: env.RELEASE == "))
            .unwrap();
        assert!(checked < first, "{job}: {checked} {first}");
    }
}

/// The address that a dry run of npm publishes to, on which nothing listens.
const DRY_NPM: &str = " --dry-run --registry http://127.0.0.1:9/";

/// The actions that a publishing job may take with no condition, by the start of their step.
const UNCONDITIONED_USES: [&str; 4] = [
    "uses: actions/checkout@",
    "uses: actions/download-artifact@",
    "uses: actions/setup-node@",
    "uses: astral-sh/setup-uv@",
];

/// The commands that a publishing job may run with no condition, each as its whole `run:`, after
/// nothing but the step's name and, for the gate, its token.
const UNCONDITIONED_RUNS: [&str; 3] = [
    "run: python3 -I packaging/gate.py",
    "run: python3 -I packaging/package.py sums --check sums/SHA256SUMS artefacts/*",
    "run: |\n          mkdir dists\n          while read -r file; do cp \"artefacts/$file\" dists/; done < <(python3 -I packaging/package.py pypi-files)",
];

/// The lines of `step` that are no comment, each without a comment that follows it on its line.
fn code(step: &str) -> Vec<&str> {
    let lines = step.lines().filter(|l| !l.trim_start().starts_with('#'));
    lines
        .map(|l| l.split(" #").next().unwrap().trim_end())
        .collect()
}

/// While `RELEASE` says `dry`, no step can publish, and each dry run is its publishing step's command.
///
/// Scenario: `release.yml` is read: its one value `RELEASE`, and every step of each publishing job.
///
/// Expected behavior:
/// - `RELEASE` is set once, at the top, to `dry`, and nothing else in the workflow, but a comment, names it but the steps' conditions;
/// - every step of a publishing job is one of a short list of actions and commands that publish nothing, or runs only when `RELEASE` is `dry` or only when it is `real`, so a command never heard of is held too;
/// - every step that publishes (npm, the action of `PyPI`, skopeo's push, `gh release create`) runs only when `RELEASE` is `real`;
/// - an npm command in the dry step, cut of any comment, is the publishing step's own with the dry flag and an address nothing listens on.
#[test]
fn while_the_release_is_dry_no_step_can_publish() {
    let release = held("workflows/release.yml");
    let named: Vec<&str> = release
        .lines()
        .filter(|line| line.contains("RELEASE") && !line.trim_start().starts_with('#'))
        .collect();
    let (set, conditions): (Vec<&str>, Vec<&str>) = named
        .into_iter()
        .partition(|line| !line.contains("if: env.RELEASE == "));
    assert_eq!(set, ["  RELEASE: dry"], "{set:?}");
    assert_eq!(conditions.len(), 8, "{conditions:?}");

    let publishes = [
        "npm publish",
        "uses: pypa/gh-action-pypi-publish@",
        "skopeo copy",
        "gh release create",
    ];
    for job in PUBLISHING {
        let steps: Vec<String> = steps(&release, job)
            .iter()
            .map(|s| code(s).join("\n"))
            .collect();
        // A step's condition is its one `if:` line, whole, never a line that begins so.
        let condition = |step: &str, on: &str| {
            let ifs: Vec<&str> = step
                .lines()
                .map(str::trim)
                .filter(|l| l.starts_with("if:"))
                .collect();
            ifs == [format!("if: env.RELEASE == '{on}'")]
        };
        for step in &steps {
            let first = step
                .lines()
                .find(|l| !l.starts_with("name: "))
                .unwrap_or(step);
            let known_use = UNCONDITIONED_USES
                .iter()
                .any(|u| step.starts_with(u) || first.trim_start().starts_with(u))
                && !step.contains("run:");
            // Before its `run:`, a listed command's step holds its name and the gate's token
            // alone: no condition, no shell of its own, nothing else that could run.
            let head_allowed = ["env:", "GH_TOKEN: ${{ github.token }}"];
            let known_run = step.split_once("        run: ").is_some_and(|(head, _)| {
                head.lines()
                    .skip(1)
                    .all(|l| head_allowed.contains(&l.trim()))
                    && head.starts_with("name: ")
            }) && UNCONDITIONED_RUNS
                .iter()
                .any(|r| step.ends_with(&format!("        {r}")));
            let gated = condition(step, "dry") || condition(step, "real");
            assert!(
                known_use || known_run || gated,
                "{job}: a step with no condition is no step of the list: {step}"
            );
            assert!(!step.contains("if:") || gated, "{job}: {step}");
            let publishing = publishes.iter().any(|p| step.contains(p)) && !step.contains(DRY_NPM);
            assert!(!publishing || condition(step, "real"), "{job}: {step}");
        }
        let real: Vec<&String> = steps.iter().filter(|s| condition(s, "real")).collect();
        let dry: Vec<&String> = steps.iter().filter(|s| condition(s, "dry")).collect();
        assert_eq!((real.len(), dry.len()), (1, 1), "{job}");
        let npm = |step: &str| -> Vec<String> {
            step.lines()
                .filter(|l| l.contains("npm publish"))
                .map(str::to_owned)
                .collect()
        };
        assert!(npm(dry[0]).iter().all(|l| l.contains(DRY_NPM)), "{job}");
        let dried: Vec<String> = npm(dry[0])
            .iter()
            .map(|l| l.replacen(DRY_NPM, "", 1))
            .collect();
        assert_eq!(dried, npm(real[0]), "{job}");
    }
}
