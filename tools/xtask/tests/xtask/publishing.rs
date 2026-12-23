// SPDX-License-Identifier: Apache-2.0
//! The publishing jobs of `release.yml`: when they run, what they wait on, the action that uploads to `PyPI` against the image that each dry run checks, and the exact text of what runs while the release is dry; and where each program is built and run.

use crate::workflow::{held, steps};

/// The publishing jobs of `release.yml`, in the order that they run.
const PUBLISHING: [&str; 4] = [
    "publish-npm",
    "publish-pypi",
    "publish-image",
    "publish-github",
];

/// Each publishing job runs on `main` for an untagged version, on a push only when it is stable, and goes on past no failure.
///
/// Scenario: the head and the steps of each publishing job of `release.yml` are read.
///
/// Expected behavior:
/// - it runs behind the environment `release`, on `main` for a version with no tag: by hand for any such version, on a push only for a stable one, never for a pull request;
/// - nothing goes on past a failure. Its steps, the gate's first and the check of each file before any other, are the text that `while_the_release_is_dry_what_runs_is_held` holds, and the step that publishes comes after all of them.
#[test]
fn each_publishing_job_runs_on_main_for_an_untagged_version() {
    let release = held("workflows/release.yml");
    for job in PUBLISHING {
        let (_, rest) = release.split_once(&format!("\n  {job}:\n")).unwrap();
        let (head, _) = rest.split_once("\n    steps:\n").unwrap();
        assert!(head.contains("\n    environment: release\n"), "{job}");
        assert!(head.contains("\n    if: github.ref == 'refs/heads/main' && needs.plan.outputs.untagged == 'true' && (github.event_name == 'workflow_dispatch' || (github.event_name == 'push' && needs.plan.outputs.stable == 'true'))\n"), "{job}");
        let steps = steps(&release, job);
        assert!(
            steps.iter().all(|step| !step.contains("continue-on-error")),
            "{job}"
        );
    }
}

/// What the publishing jobs' condition reads, `plan`'s outputs `untagged` and `stable`, is wired as held.
///
/// Scenario: the outputs of the job `plan` of `release.yml` and its step with the id `tagged` are read.
///
/// Expected behavior:
/// - the job's outputs hold the two exact lines that pass the step's `untagged` and `stable` on;
/// - the step's whole text, but for its comment lines, is the text held here: it asks the remote for the tag `v<version>` and writes both outputs.
#[test]
fn plan_says_whether_the_version_is_untagged_and_stable_as_held() {
    let release = held("workflows/release.yml");
    let (_, plan) = release.split_once("\n  plan:\n").unwrap();
    let (outputs, _) = plan.split_once("\n    steps:\n").unwrap();
    for held in [
        "      untagged: ${{ steps.tagged.outputs.untagged }}",
        "      stable: ${{ steps.tagged.outputs.stable }}",
    ] {
        assert!(outputs.lines().any(|line| line == held), "{held}");
    }
    let tagged: Vec<_> = steps(&release, "plan")
        .into_iter()
        .map(held_text)
        .filter(|text| text.starts_with("id: tagged\n"))
        .collect();
    assert_eq!(tagged, [TAGGED]);
}

const TAGGED: &str = r#"id: tagged
        name: Say whether the version is untagged
        run: |
          version=$(python3 -I packaging/package.py version | jq -r .version)
          found=0
          git ls-remote --exit-code --tags origin "refs/tags/v$version" > /dev/null || found=$?
          python3 -I packaging/package.py untagged "$found" >> "$GITHUB_OUTPUT"
          python3 -I packaging/package.py stable >> "$GITHUB_OUTPUT""#;

/// The step that uploads to `PyPI` runs the action at the commit whose image every dry run checks by its digest.
///
/// Scenario: every line of `release.yml` that names the `PyPI` upload action is read, whatever the form of its key or its quoting, but for comment lines; and the image of `pypi-action` in `packaging/release.toml`.
///
/// Expected behavior:
/// - one line names the action, and its commit, after `pypa/gh-action-pypi-publish@` up to the first space or quote, is the tag of that image: a bump of either alone, or a second step that uses the action, is red.
#[test]
fn the_pypi_upload_runs_the_image_that_each_dry_run_checks() {
    let release = held("workflows/release.yml");
    let used: Vec<_> = release
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| line.split_once("pypa/gh-action-pypi-publish@"))
        .map(|(_, pin)| pin.split([' ', '"', '\'']).next().unwrap_or(pin))
        .collect();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let packaging = std::fs::read_to_string(root.join("packaging/release.toml")).unwrap();
    let packaging: toml::Table = packaging.parse().unwrap();
    let image = packaging["pypi-action"]["image"].as_str().unwrap();
    let tag = image
        .strip_prefix("ghcr.io/pypa/gh-action-pypi-publish:")
        .unwrap();
    assert_eq!(
        used,
        [tag],
        "one step of `release.yml` uses the `PyPI` upload action, at the commit that is the tag of `pypi-action`'s image in `packaging/release.toml`: where the action was bumped, move that image's tag to the commit on the `uses:` line, and its digest to the one that the dry run's check then finds"
    );
}

/// The address that a dry run of npm publishes to, on which nothing listens.
const DRY_NPM: &str = " --dry-run --registry http://127.0.0.1:9/";

/// The text of every step that runs while `RELEASE` says `dry`, for each publishing job.
const DRY_STEPS: &str = include_str!("publishing-dry.txt");

/// A step's one condition line, whole, or `None` where it has none, more than one, or one that is no key.
///
/// The indentation is read because a condition is a key of the step: in what `steps` returns, a step's keys
/// stand on its first line or at exactly eight spaces. A line that begins `if:` deeper, a variable under
/// `env:` or a line of a `run:` block, only looks like the condition, and the step under it has none.
fn condition(step: &str) -> Option<&str> {
    let ifs: Vec<(usize, &str)> = step
        .lines()
        .enumerate()
        .filter(|(_, l)| l.trim_start().starts_with("if:"))
        .collect();
    let [(at, line)] = ifs[..] else {
        return None;
    };
    let key = at == 0 || (line.starts_with("        ") && !line.starts_with("         "));
    key.then(|| line.trim())
}

/// `line` with an action's pin, `@<40 hex> # v…`, cut to `@`, so that a bump of a pin changes nothing.
fn unpinned(line: &str) -> &str {
    let Some((head, pin)) = line.split_once('@') else {
        return line;
    };
    match (pin.get(..40), pin.get(40..)) {
        (Some(hex), Some(rest))
            if hex.bytes().all(|b| b.is_ascii_hexdigit()) && rest.starts_with(" # v") =>
        {
            line.get(..=head.len()).unwrap_or(line)
        }
        _ => line,
    }
}

/// The text of `step` as `DRY_STEPS` holds it: after its `name:` line, with no comment line, each pin cut.
fn held_text(step: &str) -> String {
    let lines = step.lines().enumerate();
    let kept = lines.filter(|(at, l)| {
        !(l.trim_start().starts_with('#') || *at == 0 && l.starts_with("name: "))
    });
    kept.map(|(_, l)| unpinned(l))
        .collect::<Vec<_>>()
        .join("\n")
        .trim_end()
        .to_owned()
}

/// While `RELEASE` says `dry`, what runs is exactly the text held here, and each npm dry run is its publishing step's command.
///
/// Scenario: `release.yml` is read: its one value `RELEASE`, and every step of each publishing job, against `publishing-dry.txt`.
///
/// Expected behavior:
/// - `RELEASE` is set once, at the top, to `dry`, and nothing else in the workflow, but a comment, names it but the steps' conditions;
/// - each publishing job holds exactly one step whose one condition is `if: env.RELEASE == 'real'`, free in what it runs;
/// - every other step of the job, which runs while `RELEASE` says `dry`, is, in order, the text that `publishing-dry.txt` holds for it, but for its name, its comments and its actions' pins. A change to what runs while the release is dry is a change to that text;
/// - an npm command in the dry step is the publishing step's own, with the dry flag and an address nothing listens on.
#[test]
fn while_the_release_is_dry_what_runs_is_held() {
    let release = held("workflows/release.yml");
    let named: Vec<&str> = release
        .lines()
        .filter(|line| line.contains("RELEASE") && !line.trim_start().starts_with('#'))
        .collect();
    let set: Vec<&&str> = named
        .iter()
        .filter(|line| !line.contains("if: env.RELEASE == "))
        .collect();
    assert_eq!(set, [&"  RELEASE: dry"], "{set:?}");

    let held_jobs: Vec<(&str, Vec<&str>)> = DRY_STEPS
        .split("\n== ")
        .skip(1)
        .map(|job| {
            let (name, steps) = job.split_once('\n').unwrap();
            (
                name,
                steps.split("-- \n").skip(1).map(str::trim_end).collect(),
            )
        })
        .collect();
    assert_eq!(
        held_jobs.iter().map(|(job, _)| *job).collect::<Vec<_>>(),
        PUBLISHING
    );
    for (job, pinned) in held_jobs {
        let steps = steps(&release, job);
        let (real, dry): (Vec<&str>, Vec<&str>) = steps
            .iter()
            .partition(|step| condition(step) == Some("if: env.RELEASE == 'real'"));
        assert_eq!(real.len(), 1, "{job}");
        assert_eq!(
            steps.last(),
            Some(&real[0]),
            "{job}: the step that publishes comes last"
        );
        let dry: Vec<String> = dry.iter().map(|step| held_text(step)).collect();
        assert_eq!(
            dry, pinned,
            "{job}: what runs while dry is not the text held"
        );
        let npm = |step: &str| -> Vec<String> {
            step.lines()
                .filter(|l| l.contains("npm publish"))
                .map(str::to_owned)
                .collect()
        };
        let dried: Vec<String> = dry
            .iter()
            .flat_map(|step| npm(step))
            .map(|l| l.replacen(DRY_NPM, "", 1))
            .collect();
        assert_eq!(dried, npm(real[0]), "{job}");
    }
}

/// The text of what `release-pr.yml` does, as `release-pr.txt` holds it: no comment line, each pin cut.
fn uncommented(text: &str) -> String {
    let lines = text.lines().filter(|l| !l.trim_start().starts_with('#'));
    lines
        .map(unpinned)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

/// The release pull request is opened exactly as held: by the release App's token, skipped until the App exists.
///
/// Scenario: `release-pr.yml` is read, and compared with `release-pr.txt`.
///
/// Expected behavior:
/// - its whole text, but for its comment lines and its actions' pins, is the text that `release-pr.txt` holds: its trigger, a push to `main`; its job's condition, the App's client id set; its job's environment, `release-pr`; its own token's `contents: read`; the App's token narrowed to contents and pull requests; and release-please's inputs, its own release on GitHub off. It holds how the bot is run: its trigger, its condition, its environment, its tokens and its inputs; what the bot writes, from its config, is proved by the bot's own pull request, with `ci-ok` on it.
#[test]
fn the_release_pull_request_is_opened_as_held() {
    let workflow = held("workflows/release-pr.yml");
    assert_eq!(
        uncommented(&workflow),
        uncommented(include_str!("release-pr.txt"))
    );
}

/// Returns the line of the head of `job` in `workflow` that starts with `key`, without it.
fn head_line<'a>(workflow: &'a str, job: &str, key: &str) -> &'a str {
    let (_, rest) = workflow.split_once(&format!("\n  {job}:\n")).unwrap();
    let (head, _) = rest.split_once("\n    steps:\n").unwrap();
    head.lines()
        .find_map(|line| line.strip_prefix(&format!("    {key}: ")))
        .unwrap()
}

/// A release waits on every run of the program, and a development build on none of `prove`, whose Apple-silicon runner often does not come.
///
/// Scenario: the `needs` of each publishing job and of the job `dev` of `release.yml` are read.
///
/// Expected behavior:
/// - `publish-npm` needs `attest` and every job that runs the program: `prove`, `prove-musl` and `prove-clients`; each later publishing job needs the one before it;
/// - `dev` needs `attest`, `prove-musl` and `prove-clients`, and not `prove`.
#[test]
fn a_release_waits_on_every_run_and_a_development_build_on_no_run_of_prove() {
    let release = held("workflows/release.yml");
    assert_eq!(
        head_line(&release, "publish-npm", "needs"),
        "[plan, attest, prove, prove-musl, prove-clients]"
    );
    for pair in PUBLISHING.windows(2) {
        let before = format!("[plan, {}]", pair[0]);
        assert_eq!(head_line(&release, pair[1], "needs"), before, "{}", pair[1]);
    }
    assert_eq!(
        head_line(&release, "dev", "needs"),
        "[attest, prove-musl, prove-clients]"
    );
}

/// Each program is built on its platform's builder and run on its runner, and the Apple-silicon program is held to its signature before it is packed.
///
/// Scenario: the jobs `build`, `prove` and `prove-musl` of `release.yml` are read, and the steps of `build`, each found by its text without its comment lines.
///
/// Expected behavior:
/// - `build` runs on the matrix's `builder`, and `prove` and `prove-musl` on its `runner`;
/// - one step of `build`, for `aarch64-apple-darwin` alone, after the build and before the packing, runs `codesign --verify` on the program, since the linker signs no Intel program; no other step of `build` runs `codesign`.
#[test]
fn a_program_is_built_on_its_builder_and_run_on_its_runner() {
    let release = held("workflows/release.yml");
    let runs_on = |job: &str| head_line(&release, job, "runs-on");
    assert_eq!(
        [runs_on("build"), runs_on("prove"), runs_on("prove-musl")],
        [
            "${{ matrix.builder }}",
            "${{ matrix.runner }}",
            "${{ matrix.runner }}"
        ]
    );
    let steps = steps(&release, "build");
    let at = |text: &str| {
        steps
            .iter()
            .position(|step| held_text(step).contains(text))
            .unwrap()
    };
    let signed = steps[at("codesign")];
    assert!(signed.contains("\n        if: matrix.target == 'aarch64-apple-darwin'\n"));
    assert!(signed.contains(
        "\n        run: codesign --verify --verbose \"target/$TARGET/release/kinegraph\"\n"
    ));
    let codesigns = steps.iter().map(|step| step.matches("codesign").count());
    assert_eq!(codesigns.sum::<usize>(), 1);
    assert!(at("cargo build") < at("codesign"));
    assert!(at("codesign") < at("package.py platform"));
}
