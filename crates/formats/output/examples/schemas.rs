// SPDX-License-Identifier: Apache-2.0
//! Writes the committed files that the published language's types state, and the schema of a server's settings, which their table states: the generator of `contracts/`.
//!
//! Run from anywhere in the repository:
//!
//! - `cargo run --package kinegraph-output --example schemas` writes each file that is stale, and prints `wrote <path>`;
//! - with `-- --check` it writes nothing, prints `stale <path>` with the command that mends it, and exits 1.

use std::io::{ErrorKind, Write as _};
use std::path::Path;
use std::process::ExitCode;

#[expect(
    clippy::disallowed_methods,
    reason = "this command's report is read by a person and by CI"
)]
fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let words: Vec<_> = std::env::args_os().skip(1).collect();
    let check = words == ["--check"];
    if !check && !words.is_empty() {
        return Err("give nothing, which writes the files, or `--check`".into());
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut stdout = std::io::stdout().lock();
    let mut exit = ExitCode::SUCCESS;
    let files = kinegraph_output::generated();
    for file in files.into_iter().chain([settings::generated()]) {
        let place = root.join(file.path);
        let committed = match std::fs::read_to_string(&place) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        if !file.stale(committed.as_deref()) {
            continue;
        }
        if check {
            exit = ExitCode::FAILURE;
            writeln!(
                stdout,
                "stale {}: run `cargo run --package kinegraph-output --example schemas`, and commit what it writes",
                file.path
            )?;
        } else {
            std::fs::write(&place, &file.text)?;
            writeln!(stdout, "wrote {}", file.path)?;
        }
    }
    Ok(exit)
}
