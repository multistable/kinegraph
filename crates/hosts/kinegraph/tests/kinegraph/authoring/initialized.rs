// SPDX-License-Identifier: Apache-2.0
//! `init`, run as an author runs it: its line and its next actions, each run as it is written, the second also on a machine without the language's tools; the refusal of its words in their order; and law W1, a project that it writes passing as it stands, once for each language (project §3, §8).
//!
//! A case of W1 runs `init`, then starts the project's own worker's program with `--manifests`, in the project's folder and within a time of the case's own, and holds that what it prints is the lock file that `init` wrote: that proves the lock file that the build holds, and builds the program before any leaf starts it, so that no leaf spends its own time on a first build. Then `check` and `kinds lock --check` are each given the project's folder, between them `test` is run by `init`'s first next action; then `dev` is started by `test`'s next action, which is `init`'s second, and the run that its `ready`'s `start` starts is waited for and read by `runs start`'s next actions, by [`developed`](crate::developed::developed), as in the first session: the five steps of the walk, `init`, `test`, `dev`, `runs start` and `runs wait`, each after the first the line that the step before gave, run as it is written. The language's tools take the program's own build of the library at the program's version, as [`libraries`](crate::libraries) gives it: Python from a wheel built once in the run, in a folder that uv is told of, and a cache of the case's own, since uv caches a wheel of that folder by its name and every build of this tree gives one name; Rust patched in from this checkout by a cargo configuration above the project, offline. Neither case is skipped: where a tool is missing, it fails and says what to run.
//!
//! uv's own lock file, which the Python project gains as uv first runs, names the folder of wheels of this machine; that is so only of a build of the library that no release publishes, and so the case holds the installed library to the wheel by its files, and not by what that lock file says.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

use crate::developed::developed;
use crate::libraries::{Wheel, checkout, patched, succeeded, variables, wheel, with_uv};
use crate::logged::logged;
use crate::ran::{ended_within, ran, ran_as_written};
use crate::running::PATIENCE;
use crate::shared::folder;
use crate::telling_the_runner::ended_told_temporal;

/// How long a case gives the project's worker's program to build and give its manifests.
const BUILDING: Duration = Duration::from_secs(600);

/// `init`'s line names the new folder as the system resolves it and the files that it wrote; its next actions are `test`, then `dev`, of that folder, and the first runs as it is written, naming the second as its own next action. The second runs as it is written in each case of law W1, below.
///
/// Scenario: a folder `the start`, whose name holds a space, holds nothing; `init refunds` is run there; then its first next action is run by `/bin/sh`, from another folder, with the program's own folder on `PATH`.
///
/// Expected behavior:
/// - `init` answers `ok`, its `command` `kinegraph init` and its `args` the name, with the folder `the start/refunds` as the system resolves it, carried as a line carries a path, and the eight files of a project in Python, and exits 0;
/// - its next actions are `kinegraph test`, then `kinegraph dev`, of the folder, whole and in single quotes;
/// - the first, run as it is written, answers `test`'s line, `ok`, with `passed` 1, and exits 0, and its one next action is `init`'s second.
#[test]
fn the_next_actions_of_init_name_its_folder_and_the_first_runs_as_it_is_written() {
    let started = folder("tnaoirawi");
    let start = started.join("the start");
    std::fs::create_dir(&start).unwrap();

    let (line, exit) = ran(&["init", "refunds"], &start, &[]);

    assert_eq!(exit, Some(0), "{line}");
    let made = std::fs::canonicalize(start.join("refunds")).unwrap();
    assert_eq!(
        (&line["ok"], &line["command"], &line["args"]),
        (
            &json!(true),
            &json!("kinegraph init"),
            &json!({"name": "refunds"})
        )
    );
    assert_eq!(
        line["result"],
        json!({"folder": cli_runtime::cut_path(&made), "files": ["kinegraph.toml", "refunds.workflow.json", "worker.py", "pyproject.toml", "kinds.lock.json", "refunds.scenario.json", "event.json", ".gitignore"]})
    );
    let commands: Vec<&str> = (line["next_actions"].as_array().unwrap().iter())
        .map(|action| action["command"].as_str().unwrap())
        .collect();
    assert_eq!(
        commands,
        [
            format!("kinegraph test '{}'", made.display()),
            format!("kinegraph dev '{}'", made.display())
        ]
    );
    let program = Path::new(env!("CARGO_BIN_EXE_kinegraph")).parent().unwrap();
    let mut path = program.as_os_str().to_owned();
    path.push(":/usr/bin:/bin");
    let next = Command::new("/bin/sh")
        .args(["-c", commands[0]])
        .current_dir(&started)
        .env_clear()
        .env("PATH", path)
        .output()
        .unwrap();
    let tested: Value = serde_json::from_slice(&next.stdout).unwrap();
    assert_eq!(next.status.code(), Some(0), "{tested}");
    assert_eq!(
        (&tested["ok"], &tested["command"], &tested["result"]),
        (
            &json!(true),
            &json!("kinegraph test"),
            &json!({"passed": 1})
        )
    );
    assert_eq!(tested["next_actions"], json!([line["next_actions"][1]]));
}

/// `init`'s second next action, run as it is written on a machine without uv, refuses `dev` before it begins as `kinds lock` would be refused, with the fix that the refusal gives (project §5, §7).
///
/// Scenario: from an empty folder, `init refunds` is run; then its second next action is run by `sh`, from that folder, with the program's own folder alone on `PATH`, which holds no uv, and `KINEGRAPH_LISTEN` a port of `127.0.0.1` that the system chooses.
///
/// Expected behavior:
/// - `dev` writes one line, `ok` `false`, of `kinegraph dev`: `manifests_not_given`, its code `invalid_input`, answered by the `caller`, with a fix; its details are the worker's program's words, `--manifests` last, and `why` `not_started`, and neither `said` nor `said_count`;
/// - it exits 6, and its standard error is its log alone.
#[test]
fn the_dev_of_init_on_a_machine_without_uv_is_refused_as_manifests_not_given() {
    let started = folder("tdoioamwu");
    let (line, exit) = ran(&["init", "refunds"], &started, &[]);
    assert_eq!(exit, Some(0), "{line}");
    let program = Path::new(env!("CARGO_BIN_EXE_kinegraph")).parent().unwrap();

    let written = dev(&line);
    let child = Command::new("/bin/sh")
        .args(["-c", &format!("exec {written}")])
        .env_clear()
        .env("PATH", program)
        .env("KINEGRAPH_LISTEN", "127.0.0.1:0")
        .current_dir(&started)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let ended = ended_within(child, PATIENCE, written);

    let out = String::from_utf8(ended.stdout).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 1, "{out}");
    let refused: Value = serde_json::from_str(lines[0]).unwrap();
    let error = &refused["error"];
    assert_eq!(
        (
            &refused["ok"],
            &refused["command"],
            &error["reason"],
            &error["code"],
            &error["answers"],
            refused["fix"].is_string()
        ),
        (
            &json!(false),
            &json!("kinegraph dev"),
            &json!("manifests_not_given"),
            &json!("invalid_input"),
            &json!("caller"),
            true
        ),
        "{refused}"
    );
    let details = &error["details"];
    assert_eq!(
        (
            &details["command"],
            &details["why"],
            details.get("said"),
            details.get("said_count")
        ),
        (
            &json!(["uv", "run", "worker.py", "--manifests"]),
            &json!("not_started"),
            None,
            None
        ),
        "{refused}"
    );
    assert_eq!(ended.status.code(), Some(6), "{refused}");
    logged(&ended.stderr);
}

/// The words of `init` are judged in their order: the second switch is refused where it comes before a name that does not fit, and the name where it comes first; and nothing is written.
///
/// Scenario: from an empty folder, `init --python --rust 1x` is run, then `init 1x --python --rust`.
///
/// Expected behavior:
/// - the first is `invalid_argument` of `--rust`, which `--python` excludes; the second of `name`, a workflow's name that opens with a letter; each exits 2;
/// - the folder holds nothing.
#[test]
fn the_words_of_init_are_judged_in_their_order() {
    let started = folder("twoiajito");

    let lines = [
        ran(&["init", "--python", "--rust", "1x"], &started, &[]),
        ran(&["init", "1x", "--python", "--rust"], &started, &[]),
    ];

    let refused: Vec<(&Value, &Value, Option<i32>)> = (lines.iter())
        .map(|(line, exit)| {
            (
                &line["error"]["reason"],
                &line["error"]["details"]["argument"],
                *exit,
            )
        })
        .collect();
    assert_eq!(
        refused,
        [
            (&json!("invalid_argument"), &json!("--rust"), Some(2)),
            (&json!("invalid_argument"), &json!("name"), Some(2)),
        ]
    );
    assert_eq!(std::fs::read_dir(&started).unwrap().count(), 0);
}

/// Returns how the worker's program of the project in `project` ends when its project file's command is started there with `arguments` after it, with `variables` alone, within [`BUILDING`], and that command as a failure names it.
///
/// # Panics
///
/// Where it does not end within that time.
fn program_ran(
    project: &Path,
    arguments: &[&str],
    variables: &[(OsString, OsString)],
) -> (Output, String) {
    let file = std::fs::read_to_string(project.join("kinegraph.toml")).unwrap();
    let words: Vec<String> = (file.split_once("command = [").unwrap().1)
        .split_once(']')
        .unwrap()
        .0
        .split(", ")
        .map(|word| word.trim_matches('"').to_owned())
        .collect();
    let child = Command::new(&words[0])
        .args(&words[1..])
        .args(arguments)
        .current_dir(project)
        .env_clear()
        .envs(variables.iter().cloned())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("{words:?} did not start: {error}"));
    let what = format!("{words:?} {}", arguments.join(" "));
    (ended_within(child, BUILDING, &what), what)
}

/// Returns what the worker's program of the project in `project` prints with `--manifests` after its command, with `variables` alone.
///
/// # Panics
///
/// Where it ends otherwise than with success, with what it said.
pub(crate) fn manifests(project: &Path, variables: &[(OsString, OsString)]) -> Vec<u8> {
    let (ran, what) = program_ran(project, &["--manifests"], variables);
    let fix = "the worker's program is built and started with the language's own tools";
    succeeded(&what, &ran, fix);
    ran.stdout
}

/// Runs `check` of the project `name` in `case`, `test` by `init`'s first next action in its line `initialized`, as it is written, and `kinds lock --check`, after it holds that its worker's program gives the lock file that `init` wrote, each with `variables` alone; and returns the project's folder, and `test`'s one next action as it is written, which it holds to be `init`'s second.
pub(crate) fn passes(
    case: &Path,
    name: &str,
    variables: &[(OsString, OsString)],
    initialized: &Value,
) -> (PathBuf, String) {
    let project = case.join(name);
    let given = manifests(&project, variables);
    let lock = std::fs::read(project.join("kinds.lock.json")).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&given),
        String::from_utf8_lossy(&lock),
        "the program's manifests and the lock file that `init` wrote"
    );
    let resolved = project.canonicalize().unwrap();
    let lock_path = resolved.join("kinds.lock.json");
    let test = initialized["next_actions"][0]["command"].as_str().unwrap();
    let lines = [
        ran(&["check", name], case, variables),
        ran_as_written(test, case, variables),
        ran(&["kinds", "lock", name, "--check"], case, variables),
    ];
    let results = [
        json!({"documents": 1}),
        json!({"passed": 1}),
        json!({"path": cli_runtime::cut_path(&lock_path), "count": 1, "written": false}),
    ];
    for ((line, exit), result) in lines.iter().zip(&results) {
        assert_eq!(
            (&line["ok"], &line["result"], *exit),
            (&json!(true), result, Some(0)),
            "{line}"
        );
    }
    let tested = &lines[1].0;
    assert_eq!(
        (&tested["command"], &tested["next_actions"]),
        (
            &json!("kinegraph test"),
            &json!([initialized["next_actions"][1]])
        ),
        "{tested}"
    );
    let dev = tested["next_actions"][0]["command"].as_str().unwrap();
    (resolved, dev.to_owned())
}

/// A project in Python that `init` writes passes as it stands, where uv takes the program's own build of the library: its program gives the lock file that `init` wrote, `check` refuses nothing in it, `test` passes, `kinds lock --check` passes, and a run that `dev`'s `start` starts completes; and what its environment holds is that very build.
///
/// Scenario: the library's wheel is built with the release's commands; `init order-refunds` is run in a folder of the case's own, then the project's command with `--manifests`, then `check` of the project, `test` by `init`'s first next action, `kinds lock --check` of the project, `dev` by `test`'s next action, a run by the `start` of `dev`'s `ready`, `runs wait` by `runs start`'s first next action and `runs read` by its second, each of the five lines that the program gave run as it is written, with no word changed, each with uv told the wheel's folder and a cache of the case's own. The case needs `uv` in the checkout's `target/tools/bin`, `python3`, and the network for the build's packages and for pydantic; where they are not there, it fails and says what to run.
///
/// Expected behavior:
/// - `init` answers `ok`;
/// - the program prints the lock file that `init` wrote, byte for byte;
/// - `check` answers `documents` 1, `test` `passed` 1, and `kinds lock --check` the lock file as a line carries its path, its one kind, and `written` false, each exiting 0;
/// - `test`, run by `init`'s first next action, names one next action, `init`'s second;
/// - `runs start`'s next actions are `runs wait`, then `runs read`, of the run, on `dev`'s server in the space `dev`;
/// - the run that `dev`'s `start` starts completes, greeting Ada, and `dev`, told to end, ends well, and no program that it started runs;
/// - the build file requires `kinegraph==` and the version that the release gives the wheel, from `package.py version`;
/// - each file of the package `kinegraph` and the wheel's `METADATA`, in the project's environment, is the wheel's, byte for byte.
#[test]
fn a_project_in_python_that_init_writes_passes_as_it_stands() {
    let Wheel {
        file,
        folder: wheels,
        python,
    } = wheel();
    let case = folder("apipthiwpaas");
    let mut variables = with_uv();
    variables.push(("UV_FIND_LINKS".into(), wheels.into()));
    variables.push(("UV_CACHE_DIR".into(), case.join("uv-cache").into()));

    let (line, exit) = ran(&["init", "order-refunds"], &case, &variables);
    assert_eq!((&line["ok"], exit), (&json!(true), Some(0)), "{line}");
    let (project, dev) = passes(&case, "order-refunds", &variables, &line);
    developed(&case, &dev, &variables);

    let version = Command::new("python3")
        .args(["-I", "packaging/package.py", "version"])
        .current_dir(checkout())
        .env_clear()
        .envs(variables.iter().cloned())
        .output()
        .unwrap();
    let version: Value =
        serde_json::from_str(&succeeded("package.py version", &version, "")).unwrap();
    let wanted = format!(
        "dependencies = [\"kinegraph=={}\"]",
        version["python"].as_str().unwrap()
    );
    let build = std::fs::read_to_string(project.join("pyproject.toml")).unwrap();
    assert!(build.contains(&wanted), "{build}");
    let unpacked = case.join("unpacked");
    let unpack = Command::new(python)
        .args(["-I", "-m", "zipfile", "-e"])
        .arg(file)
        .arg(&unpacked)
        .output()
        .unwrap();
    succeeded("zipfile -e", &unpack, "");
    let site = std::fs::read_dir(project.join(".venv/lib"))
        .unwrap()
        .map(|entry| entry.unwrap().path().join("site-packages"))
        .next()
        .unwrap();
    let mut compared = 0;
    for from in files(&unpacked) {
        let text = from.to_string_lossy();
        if !(text.starts_with("kinegraph/") || text.ends_with(".dist-info/METADATA")) {
            continue;
        }
        let installed = std::fs::read(site.join(&from))
            .unwrap_or_else(|error| panic!("{text} is not installed: {error}"));
        assert!(
            installed == std::fs::read(unpacked.join(&from)).unwrap(),
            "{text} differs from the wheel's"
        );
        compared += 1;
    }
    assert!(compared > 1, "{compared} files compared");
}

/// Returns the paths of the files under `folder`, each from it, but those under a folder `__pycache__`.
pub(crate) fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut left = vec![folder.to_path_buf()];
    while let Some(next) = left.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name != "__pycache__") {
                    left.push(path);
                }
            } else {
                found.push(path.strip_prefix(folder).unwrap().to_path_buf());
            }
        }
    }
    found
}

/// Returns the line of `kinegraph-sdk` in the build file of `project`, a project in Rust that `init` wrote, and the line to write in its place, which takes the library with its part for Temporal, at the version that the first names.
fn library_s_lines(project: &Path) -> [String; 2] {
    let file = std::fs::read_to_string(project.join("Cargo.toml")).unwrap();
    let written = (file.lines())
        .find(|line| line.starts_with("kinegraph-sdk = "))
        .unwrap();
    let version = written.strip_prefix("kinegraph-sdk = ").unwrap();
    let with_its_part =
        format!("kinegraph-sdk = {{ version = {version}, features = [\"temporal\"] }}");
    [written.to_owned(), with_its_part]
}

/// Returns what the program of a project in Rust says where it is told the Temporal runner and takes the library without its part for Temporal: `line` is the line of the library to write.
fn without_its_part(line: &str) -> String {
    format!(
        "KINEGRAPH_RUNNER_KIND is `temporal`, and this worker is built without its part for Temporal: write the line of `kinegraph-sdk` in `Cargo.toml` as `{line}`, and build it again"
    )
}

/// Writes `line` in the build file of `project` in place of `written`, and returns the features of `kinegraph-sdk` that cargo then takes the project with, as `cargo tree` gives them, with `variables` alone: cargo resolves the project and builds nothing.
fn features_with(
    project: &Path,
    [written, line]: &[String; 2],
    variables: &[(OsString, OsString)],
) -> Vec<String> {
    let build = project.join("Cargo.toml");
    let file = std::fs::read_to_string(&build).unwrap();
    std::fs::write(&build, file.replace(written, line)).unwrap();
    let resolved = Command::new("cargo")
        .args(["tree", "--depth", "1", "--prefix", "none", "--format"])
        .arg("{p}|{f}")
        .current_dir(project)
        .env_clear()
        .envs(variables.iter().cloned())
        .output()
        .unwrap();
    let packages = succeeded("cargo tree", &resolved, "");
    let (_library, features) = (packages.lines())
        .find(|package| package.starts_with("kinegraph-sdk "))
        .and_then(|package| package.split_once('|'))
        .unwrap();
    features.split(',').map(str::to_owned).collect()
}

/// A project in Rust that `init` writes passes as it stands, where cargo takes the program's own build of the library: its program gives the lock file that `init` wrote, `check` refuses nothing in it, `test` passes, `kinds lock --check` passes, and a run that `dev`'s `start` starts completes; and its program, which takes the library without its part for Temporal, says how that part is added where it is told the Temporal runner (worker §5), and `dev`, which tells it that runner where its settings name it, says that and its end (project §5); and cargo takes the line that it says to write, with that part on.
///
/// Scenario: `init order-refunds --rust` is run in a folder of the case's own, beneath this checkout's own Cargo workspace, which holds the cargo configuration that patches the library in from this checkout and keeps cargo offline; then the project's command with `--manifests`, then `check` of the project, `test` by `init`'s first next action, `kinds lock --check` of the project, `dev` by `test`'s next action, a run by the `start` of `dev`'s `ready`, `runs wait` by `runs start`'s first next action and `runs read` by its second, each of the five lines that the program gave run as it is written, with no word changed, each building into this checkout's `target/init`, a folder that the case alone builds into and that outlives the case's own folder, which each run makes anew, so that a run builds again only what changed. The case needs the toolchain that this checkout names, and reaches no network: cargo, offline, resolves the project's libraries among the packages that this machine holds and takes the newest that fit, as an author's build does, since the project holds no lock file of cargo's; so where the machine holds newer packages than this checkout's lock file names, the library is built against those. Then `dev` is run over the project once more, with a file that names the Temporal runner, reached where nothing listens, and a store in memory, and no variable of the runner's, until the program ends. Then the project's command is run with `KINEGRAPH_RUNNER_KIND` as `temporal`. Last, the line of the library in `Cargo.toml` is written as that refusal says it, and `cargo tree` resolves the project, which builds nothing.
///
/// Expected behavior:
/// - `init` answers `ok`;
/// - the program prints the lock file that `init` wrote, byte for byte;
/// - `check` answers `documents` 1, `test` `passed` 1, and `kinds lock --check` the lock file as a line carries its path, its one kind, and `written` false, each exiting 0;
/// - `test`, run by `init`'s first next action, names one next action, `init`'s second;
/// - `runs start`'s next actions are `runs wait`, then `runs read`, of the run, on `dev`'s server in the space `dev`;
/// - the run that `dev`'s `start` starts completes, greeting Ada, and `dev`, told to end, ends well, and no program that it started runs;
/// - the program told `temporal` ends with status 1, and the last line of its standard error is the whole refusal, which names the file, and the library's line to write in it: that of the project's own version, with the feature;
/// - under `dev` it ends so too: the last `said` of the program holds that refusal, on `err`, and a `worker` its end, with status 1;
/// - with that line written, cargo resolves the project, and `kinegraph-sdk` has the feature `temporal` alone.
#[test]
fn a_project_in_rust_that_init_writes_passes_as_it_stands() {
    let case = folder("apirthiwpaas");
    patched(&case);
    let mut variables = variables();
    variables.push((
        "CARGO_TARGET_DIR".into(),
        checkout().join("target/init").into(),
    ));

    let (line, exit) = ran(&["init", "order-refunds", "--rust"], &case, &variables);
    assert_eq!((&line["ok"], exit), (&json!(true), Some(0)), "{line}");
    let (project, dev) = passes(&case, "order-refunds", &variables, &line);
    developed(&case, &dev, &variables);

    let lines = library_s_lines(&project);
    let refusal = without_its_part(&lines[1]);
    let (told, ended) = ended_told_temporal(&case, "order-refunds", &variables);
    assert_eq!(
        [told, ended],
        [
            json!({"event": "said", "untrusted": true, "worker": 1, "stream": "err", "text": refusal}),
            json!({"event": "worker", "untrusted": true, "worker": 1, "status": 1}),
        ]
    );

    variables.push(("KINEGRAPH_RUNNER_KIND".into(), "temporal".into()));
    let (refused, what) = program_ran(&project, &[], &variables);
    let said = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(1), "{what}: {said}");
    assert_eq!(
        said.lines().last(),
        Some(refusal.as_str()),
        "{what}: {said}"
    );

    assert_eq!(features_with(&project, &lines, &variables), ["temporal"]);
}

/// Returns `init`'s second next action in `line`, `kinegraph dev` of the folder, as it is written.
fn dev(line: &Value) -> &str {
    line["next_actions"][1]["command"].as_str().unwrap()
}
