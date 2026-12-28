// SPDX-License-Identifier: Apache-2.0
//! The files of a new project, in the order of the table of project §3, each with its path from the new folder and its text: those of its language, and the document, the scenario and the event file, which are the same in both. A text holds `<name>`, the workflow's name, `<namespace>`, the kind's namespace, and `<version>`, the library's version as the language spells it, where it names them, and [`files`] writes each in.

use cli_project::{DOCUMENT_ENDING, EVENT_FILE, LOCK_FILE, PROJECT_FILE, SCENARIO_ENDING};

use crate::name::Named;
use crate::{python, rust, spelt};

/// The language in which the project's kind is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Language {
    /// Python, with `--python` or with neither switch.
    Python,
    /// Rust, with `--rust`.
    Rust,
}

/// A document of the workflow `<name>`: a start, then a node of the project's kind, which greets whom the event names.
const DOCUMENT: &str = r#"{
  "kinegraph": 1,
  "name": "<name>",
  "description": "Greet someone by name.",
  "input_schema": {
    "type": "object",
    "properties": {"name": {"type": "string"}},
    "required": ["name"]
  },
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "greet", "kind": "<namespace>.greet@1", "with": {"name": {"$expr": "input.name"}}}
  ],
  "edges": [{"from": "start", "to": "greet"}],
  "output": {"greeting": {"$expr": "steps.greet.output.greeting"}}
}
"#;

/// A scenario of the document, which passes with the example of the kind's manifest.
const SCENARIO: &str = r#"{
  "scenario": 1,
  "name": "someone is greeted",
  "document": "<name>.workflow.json",
  "event": {"name": "Ada"},
  "expect": {
    "status": "completed",
    "tokens": [{"node": "greet", "port": "main", "holds": {"/greeting": "Hello, Ada."}}]
  }
}
"#;

/// The event file: what a start of the workflow takes.
const EVENT: &str = "{\"name\": \"Ada\"}\n";

/// Returns the files of a project of `named` in `language`, in the order of the table of project §3, each with its path from the new folder and its text.
pub(crate) fn files(named: &Named, language: Language) -> Vec<(String, String)> {
    let name = named.name();
    let (project, code, build, lock, ignored, version) = match language {
        Language::Python => (
            python::PROJECT_TEXT,
            ("worker.py", python::CODE),
            ("pyproject.toml", python::BUILD_FILE),
            python::LOCK_TEXT,
            python::IGNORED,
            spelt::python(env!("CARGO_PKG_VERSION")),
        ),
        Language::Rust => (
            rust::PROJECT_TEXT,
            ("src/main.rs", rust::CODE),
            ("Cargo.toml", rust::BUILD_FILE),
            rust::LOCK_TEXT,
            rust::IGNORED,
            env!("CARGO_PKG_VERSION").to_owned(),
        ),
    };
    let filled = |text: &str| {
        text.replace("<name>", name)
            .replace("<namespace>", named.namespace())
            .replace("<version>", &version)
    };
    [
        (PROJECT_FILE.to_owned(), project),
        (format!("{name}{DOCUMENT_ENDING}"), DOCUMENT),
        (code.0.to_owned(), code.1),
        (build.0.to_owned(), build.1),
        (LOCK_FILE.to_owned(), lock),
        (format!("{name}{SCENARIO_ENDING}"), SCENARIO),
        (EVENT_FILE.to_owned(), EVENT),
        (".gitignore".to_owned(), ignored),
    ]
    .into_iter()
    .map(|(path, text)| (path, filled(text)))
    .collect()
}
