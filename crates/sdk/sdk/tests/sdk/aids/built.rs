// SPDX-License-Identifier: Apache-2.0
//! The finder of a crate's example program, which `cargo test` builds in the folder of the build's profile, among the folders that hold a test's binary. It stands once, here, and the tests of other crates include it by its path.

use std::path::PathBuf;

/// Returns the path of the example `name` of the package `package`, among the folders that hold this test's binary; panics where none holds it, naming the command that builds it.
pub(crate) fn example(name: &str, package: &str) -> PathBuf {
    let binary = std::env::current_exe().unwrap();
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let built = (binary.ancestors().skip(1))
        .map(|folder| folder.join("examples").join(&file))
        .find(|built| built.is_file());
    built.unwrap_or_else(|| {
        panic!(
            "the example `{name}` is in no folder above {}: `cargo test -p {package}` builds it, and a run narrowed to one `--test` does not",
            binary.display()
        )
    })
}
