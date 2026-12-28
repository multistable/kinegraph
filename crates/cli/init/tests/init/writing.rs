// SPDX-License-Identifier: Apache-2.0
//! What `init` writes (project §3): the files of each language and nothing else, the names that `<name>` gives, the package's among them, what the build file names of the library, the lock file of the kind's namespace, and the result with its next actions.

use std::fs;

use cli_runtime::cut_path;
use serde_json::{Value, json};

use crate::aids::{initialized, standing};
use crate::shared::folder;

/// What a project in Python holds, every file and folder, in the order of their texts.
const PYTHON: [&str; 8] = [
    ".gitignore",
    "event.json",
    "kinds.lock.json",
    "kinegraph.toml",
    "pyproject.toml",
    "refunds.scenario.json",
    "refunds.workflow.json",
    "worker.py",
];

/// The files of a project in Python as the result names them, in the order of the table of project §3.
const PYTHON_FILES: [&str; 8] = [
    "kinegraph.toml",
    "refunds.workflow.json",
    "worker.py",
    "pyproject.toml",
    "kinds.lock.json",
    "refunds.scenario.json",
    "event.json",
    ".gitignore",
];

/// With `--python`, or with neither switch, `init` writes a project in Python, its files and nothing else, and its result names them in the order of the page's table.
///
/// Scenario: in two folders, `init refunds` is run with neither switch, and with `--python`.
///
/// Expected behavior:
/// - each new folder holds exactly `.gitignore`, `event.json`, `kinds.lock.json`, `kinegraph.toml`, `pyproject.toml`, the scenario and the document of `refunds`, and `worker.py`, with no `.agents` folder;
/// - each result's `files` are `kinegraph.toml`, the document, `worker.py`, `pyproject.toml`, `kinds.lock.json`, the scenario, `event.json` and `.gitignore`, in that order;
/// - the project file starts `uv run worker.py`, and the two projects are the same, file for file.
#[test]
fn neither_switch_or_python_writes_a_project_in_python_and_nothing_else() {
    let started = folder("nsopwapipane");
    let (neither, python) = (started.join("neither"), started.join("python"));
    fs::create_dir_all(&neither).unwrap();
    fs::create_dir_all(&python).unwrap();

    let written = [
        initialized(&json!({"name": "refunds"}), &neither).unwrap(),
        initialized(&json!({"name": "refunds", "python": true}), &python).unwrap(),
    ];

    for (written, at) in written.iter().zip([&neither, &python]) {
        let made = at.join("refunds");
        assert_eq!(standing(&made), PYTHON, "{}", at.display());
        assert_eq!(written.project.files, PYTHON_FILES, "{}", at.display());
    }
    assert_eq!(
        fs::read_to_string(neither.join("refunds/kinegraph.toml")).unwrap(),
        "project = 1\n\n[[workers]]\ncommand = [\"uv\", \"run\", \"worker.py\"]\n"
    );
    for file in PYTHON {
        assert_eq!(
            fs::read(neither.join("refunds").join(file)).unwrap(),
            fs::read(python.join("refunds").join(file)).unwrap(),
            "{file}"
        );
    }
}

/// With `--rust`, `init` writes a project in Rust, its files and nothing else, and its result names them in the order of the page's table.
///
/// Scenario: `init refunds --rust` is run.
///
/// Expected behavior:
/// - the new folder holds exactly `.gitignore`, `Cargo.toml`, `event.json`, `kinds.lock.json`, `kinegraph.toml`, the scenario and the document of `refunds`, and `src/main.rs`, in its folder `src`;
/// - the result's `files` are `kinegraph.toml`, the document, `src/main.rs`, `Cargo.toml`, `kinds.lock.json`, the scenario, `event.json` and `.gitignore`, in that order;
/// - the project file starts `cargo run --`, `.gitignore` names `target/`, and the build file ends with an empty `[workspace]`.
#[test]
fn rust_writes_a_project_in_rust_and_nothing_else() {
    let started = folder("rwapirane");

    let written = initialized(&json!({"name": "refunds", "rust": true}), &started).unwrap();

    let made = started.join("refunds");
    assert_eq!(
        standing(&made),
        [
            ".gitignore",
            "Cargo.toml",
            "event.json",
            "kinds.lock.json",
            "kinegraph.toml",
            "refunds.scenario.json",
            "refunds.workflow.json",
            "src/",
            "src/main.rs"
        ]
    );
    assert_eq!(
        written.project.files,
        [
            "kinegraph.toml",
            "refunds.workflow.json",
            "src/main.rs",
            "Cargo.toml",
            "kinds.lock.json",
            "refunds.scenario.json",
            "event.json",
            ".gitignore"
        ]
    );
    assert_eq!(
        fs::read_to_string(made.join("kinegraph.toml")).unwrap(),
        "project = 1\n\n[[workers]]\ncommand = [\"cargo\", \"run\", \"--\"]\n"
    );
    assert_eq!(
        fs::read_to_string(made.join(".gitignore")).unwrap(),
        "target/\n"
    );
    assert!((fs::read_to_string(made.join("Cargo.toml")).unwrap()).ends_with("\n[workspace]\n"));
}

/// A name with a hyphen names the folder, the workflow and the files of its document and its scenario as it is written, and gives the kind's namespace with each `-` written `_`, in every file that names the kind.
///
/// Scenario: `init order-refunds` is run, then `init order-refunds --rust` in another folder.
///
/// Expected behavior:
/// - each makes the folder `order-refunds`, with `order-refunds.workflow.json` and `order-refunds.scenario.json`;
/// - the document's `name` is `order-refunds`, and its node `greet` is of the kind `order_refunds.greet@1`; the scenario names the document's file;
/// - the code names `order_refunds.greet@1`, and the lock file's one kind is `order_refunds.greet` at version `1`;
/// - no file holds `<name>`, `<namespace>` or `<version>`.
#[test]
fn a_name_with_a_hyphen_gives_a_namespace_with_an_underscore() {
    let started = folder("anwahganwau");
    let rust = started.join("rust");
    fs::create_dir_all(&rust).unwrap();

    let written = [
        (
            initialized(&json!({"name": "order-refunds"}), &started).unwrap(),
            &started,
            "worker.py",
        ),
        (
            initialized(&json!({"name": "order-refunds", "rust": true}), &rust).unwrap(),
            &rust,
            "src/main.rs",
        ),
    ];

    for (written, at, code) in written {
        let made = at.join("order-refunds");
        let read = |file: &str| fs::read_to_string(made.join(file)).unwrap();
        let document: Value = serde_json::from_str(&read("order-refunds.workflow.json")).unwrap();
        assert_eq!(document["name"], "order-refunds", "{code}");
        assert_eq!(document["nodes"][1]["id"], "greet", "{code}");
        assert_eq!(
            document["nodes"][1]["kind"], "order_refunds.greet@1",
            "{code}"
        );
        let scenario: Value = serde_json::from_str(&read("order-refunds.scenario.json")).unwrap();
        assert_eq!(
            scenario["document"], "order-refunds.workflow.json",
            "{code}"
        );
        assert!(read(code).contains("\"order_refunds.greet@1\""), "{code}");
        let lock: Value = serde_json::from_str(&read("kinds.lock.json")).unwrap();
        assert_eq!(
            (
                &lock["lock"],
                &lock["kinds"][0]["kind"],
                &lock["kinds"][0]["version"],
                lock["kinds"].as_array().unwrap().len()
            ),
            (&json!(1), &json!("order_refunds.greet"), &json!("1"), 1),
            "{code}"
        );
        for file in &written.project.files {
            let text = read(file);
            for token in ["<name>", "<namespace>", "<version>"] {
                assert!(!text.contains(token), "{code} {file} {token}");
            }
        }
    }
}

/// The build file names the library at the program's version, exactly, as the language spells it, and says nothing of where the library is found.
///
/// Scenario: `init refunds` and `init refunds --rust` are run, each in a folder of its own.
///
/// Expected behavior:
/// - `pyproject.toml`'s one line of dependencies requires `kinegraph==` and a version of letters, digits and dots alone, and nothing else, and it states no build system; how the program's version is spelt there is held by law W1's case in Python, and the forms of the spelling by its own test;
/// - `Cargo.toml` requires `kinegraph-sdk = "=<the program's version>"`, the whole line;
/// - neither holds `path`, `git`, `index`, `registry`, `source`, `find-links` or `file:`.
#[test]
fn the_build_file_names_the_library_at_the_programs_version_exactly_and_not_where() {
    let started = folder("tbfntlatpveant");
    let rust = started.join("rust");
    fs::create_dir_all(&rust).unwrap();

    initialized(&json!({"name": "refunds"}), &started).unwrap();
    initialized(&json!({"name": "refunds", "rust": true}), &rust).unwrap();

    let python = fs::read_to_string(started.join("refunds/pyproject.toml")).unwrap();
    let cargo = fs::read_to_string(rust.join("refunds/Cargo.toml")).unwrap();
    let dependencies: Vec<&str> = (python.lines())
        .filter(|line| line.starts_with("dependencies"))
        .collect();
    let [line] = dependencies[..] else {
        panic!("{python}");
    };
    let version = (line.strip_prefix("dependencies = [\"kinegraph=="))
        .and_then(|rest| rest.strip_suffix("\"]"))
        .unwrap_or_else(|| panic!("{line}"));
    assert!(
        !version.is_empty()
            && (version.chars()).all(|letter| letter.is_ascii_alphanumeric() || letter == '.'),
        "{line}"
    );
    assert!(!python.contains("build-system"), "{python}");
    let pinned = format!("\nkinegraph-sdk = \"={}\"\n", env!("CARGO_PKG_VERSION"));
    assert!(cargo.contains(&pinned), "{cargo}");
    for (file, text) in [("pyproject.toml", &python), ("Cargo.toml", &cargo)] {
        for word in [
            "path",
            "git",
            "index",
            "registry",
            "source",
            "find-links",
            "file:",
        ] {
            assert!(!text.contains(word), "{file} {word}");
        }
    }
}

/// The build file names its package after the project, `<name>-worker`, in each language, so that two projects of two names that one machine builds into one folder are two packages.
///
/// Scenario: `init refunds` and `init order-refunds` are run, each in Python and in Rust, each in a folder of its own.
///
/// Expected behavior:
/// - `pyproject.toml` opens `[project]` with `name = "refunds-worker"`, and `name = "order-refunds-worker"`, as the name was written;
/// - `Cargo.toml` opens `[package]` with the same two names.
#[test]
fn the_build_file_names_its_package_after_the_project() {
    let started = folder("tbfnipatp");

    for name in ["refunds", "order-refunds"] {
        let named = |language: &str| {
            let at = started.join(language).join(name);
            fs::create_dir_all(&at).unwrap();
            let rust = language == "rust";
            initialized(&json!({"name": name, "rust": rust}), &at).unwrap();
            at.join(name)
        };
        let python = fs::read_to_string(named("python").join("pyproject.toml")).unwrap();
        let cargo = fs::read_to_string(named("rust").join("Cargo.toml")).unwrap();

        let package = format!("name = \"{name}-worker\"\n");
        assert!(
            python.starts_with(&format!("[project]\n{package}")),
            "{python}"
        );
        assert!(
            cargo.starts_with(&format!("[package]\n{package}")),
            "{cargo}"
        );
    }
}

/// The result's folder is the new folder as the system resolves it, though the start folder is reached through a link, and its next actions are `kinegraph test`, then `kinegraph dev`, of that folder, as one shell word.
///
/// Scenario: a folder `the start`, whose name holds a space, is reached through the link `linked`, and `init refunds` is run there.
///
/// Expected behavior:
/// - the result's `folder` is `the start/refunds` as the system resolves it, and no path through `linked`, carried as a line carries a path;
/// - the next actions are `kinegraph test '<folder>'`, then `kinegraph dev '<folder>'`, the folder whole and in single quotes, each with its description.
#[test]
fn the_folder_is_the_new_folder_as_the_system_resolves_it() {
    let started = folder("tfitnfatsri");
    let real = started.join("the start");
    fs::create_dir_all(&real).unwrap();
    std::os::unix::fs::symlink(&real, started.join("linked")).unwrap();

    let written = initialized(&json!({"name": "refunds"}), &started.join("linked")).unwrap();

    let resolved = fs::canonicalize(real.join("refunds")).unwrap();
    assert_eq!(written.project.folder, cut_path(&resolved));
    let resolved = resolved.to_str().unwrap();
    let commands: Vec<(&str, &str)> = (written.next_actions.iter())
        .map(|action| (action.command.as_str(), action.description.as_str()))
        .collect();
    assert_eq!(
        commands,
        [
            (
                format!("kinegraph test '{resolved}'").as_str(),
                "Rehearse the project's scenario against its document."
            ),
            (
                format!("kinegraph dev '{resolved}'").as_str(),
                "Serve the project's folder on this machine while its author works on it."
            )
        ]
    );
}
