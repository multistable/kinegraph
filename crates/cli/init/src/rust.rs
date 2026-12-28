// SPDX-License-Identifier: Apache-2.0
//! What `init` writes of a project in Rust (project §3): the project file, the worker's program, the file by which Cargo builds and starts it, the lock file that the program gives, and `.gitignore`. Each text holds `<name>`, the name that `init` was given, `<namespace>`, the kind's namespace, and `<version>`, the program's version, where it names them.

/// The project file: Cargo starts the worker's program, and hands it every word after `--`.
pub(crate) const PROJECT_FILE: &str = r#"project = 1

[[workers]]
command = ["cargo", "run", "--"]
"#;

/// The worker's program, which carries the kind `<namespace>.greet@1`.
pub(crate) const CODE: &str = r#"//! The worker's program: it carries the project's kind, and gives its manifest when asked.

use std::process::ExitCode;

use kinegraph_sdk::{Failed, Job, Worker, effect};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What a greeting takes.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Greet {
    /// Who is greeted.
    #[schemars(transform = kinegraph_sdk::takes::expression)]
    name: String,
}

/// What a greeting gives.
#[derive(Serialize, JsonSchema)]
struct Greeted {
    /// What they are told.
    greeting: String,
}

/// Greets someone by name.
async fn greet(_job: Job, config: Greet) -> Result<Greeted, Failed> {
    Ok(Greeted {
        greeting: format!("Hello, {}.", config.name),
    })
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let example = Greet {
        name: "Ada".to_owned(),
    };
    let greeted = Greeted {
        greeting: "Hello, Ada.".to_owned(),
    };
    let kind = effect("<namespace>.greet@1", "Greet someone by name.", greet)
        .example(example, greeted);
    let worker = Worker::default().carry(kind);
    match worker.run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
"#;

/// The file by which Cargo builds and starts the program: it names its package `<name>-worker`, so that Cargo keeps two projects of two names apart where it builds both into one folder; it names the library at the program's version, exactly, and says nothing of where it is found; the other libraries by their major version, with the features that the code uses.
pub(crate) const BUILD_FILE: &str = r#"[package]
name = "<name>-worker"
version = "0.1.0"
edition = "2024"

[dependencies]
kinegraph-sdk = "=<version>"
schemars = "1"
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["macros", "rt"] }

# The project is a workspace of its own, so Cargo builds it wherever it stands.
[workspace]
"#;

/// The lock file, what the program gives for `--manifests`, byte for byte.
pub(crate) const LOCK_FILE: &str = concat!(
    r#"{"lock":1,"kinds":[{"shape":"effect","manifest":1,"kind":"<namespace>.greet","version":"1","description":"Greet someone by name.","config":{"type":"object","additionalProperties":false,"properties":{"name":{"type":"string","description":"Who is greeted.","x-takes":"expression"}},"required":["name"],"description":"What a greeting takes."},"ports":{"main":{"schema":{"type":"object","properties":{"greeting":{"type":"string","description":"What they are told."}},"required":["greeting"],"description":"What a greeting gives."}}},"examples":[{"with":{"name":"Ada"},"port":"main","output":{"greeting":"Hello, Ada."}}]}]}"#,
    "\n"
);

/// `.gitignore`: the folder that Cargo writes into.
pub(crate) const IGNORED: &str = "target/\n";
