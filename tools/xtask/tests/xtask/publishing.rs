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

/// While `RELEASE` says `dry`, no step can publish, and each dry run is its publishing step's command.
///
/// Scenario: `release.yml` is read: its one value `RELEASE`, and each step of each publishing job that publishes or makes a dry run.
///
/// Expected behavior:
/// - `RELEASE` is set once, at the top, to `dry`, and nothing else in the workflow, but a comment, names it but the steps' conditions;
/// - every step that publishes (npm, the action of `PyPI`, skopeo's push, `gh release create`) runs only when `RELEASE` is `real`;
/// - every other step under a condition runs only when it is `dry`, and an npm command there is the publishing step's own, with the dry flag and an address nothing listens on.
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
        let steps = steps(&release, job);
        let real: Vec<&&str> = steps
            .iter()
            .filter(|s| s.contains("if: env.RELEASE == 'real'\n"))
            .collect();
        let dry: Vec<&&str> = steps
            .iter()
            .filter(|s| s.contains("if: env.RELEASE == 'dry'\n"))
            .collect();
        assert_eq!((real.len(), dry.len()), (1, 1), "{job}");
        for step in &steps {
            let code: Vec<&str> = step
                .lines()
                .filter(|l| !l.trim_start().starts_with('#'))
                .collect();
            let code = code.join("\n");
            let publishing = publishes.iter().any(|p| code.contains(p)) && !code.contains(DRY_NPM);
            assert!(!publishing || real.contains(&step), "{job}: {step}");
        }
        let npm = |step: &str| -> Vec<String> {
            step.lines()
                .filter(|l| l.contains("npm publish"))
                .map(str::to_owned)
                .collect()
        };
        let dried: Vec<String> = npm(dry[0])
            .iter()
            .map(|l| l.replacen(DRY_NPM, "", 1))
            .collect();
        assert!(npm(dry[0]).iter().all(|l| l.contains(DRY_NPM)), "{job}");
        assert_eq!(dried, npm(real[0]), "{job}");
    }
}
