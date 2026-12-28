// SPDX-License-Identifier: Apache-2.0
//! What the cases of law W1 give a project that `init` wrote, so that the language's tools take the program's own build of the library at the program's version (project §3): for Python, a wheel of the library built once in a run of the tests with the release's own commands, in a folder that uv is told of; for Rust, a cargo configuration above the project that patches the library in from this checkout by its path, offline. Each starts what it needs from this checkout, and where something is missing it fails and says what to run.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

use crate::shared::folder;

/// Returns this checkout's folder, as the system resolves it.
pub(crate) fn checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

/// Returns the `PATH` of the test's own, with the checkout's pinned tools before it, after it holds that `uv` stands among them.
fn tools_path() -> OsString {
    let tools = checkout().join("target/tools/bin");
    assert!(
        tools.join("uv").is_file(),
        "the case needs the pinned `uv` in {}: run `cargo xtask doctor --install`",
        tools.display()
    );
    let mut path = tools.into_os_string();
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    path
}

/// Returns the variables that a program that a case starts runs with: those of the test's own by which the language's tools find their homes and toolchains, and `path` as `PATH`.
fn kept(path: OsString) -> Vec<(OsString, OsString)> {
    let kept = ["HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN", "CARGO_HOME"];
    let mut variables: Vec<(OsString, OsString)> = (kept.into_iter())
        .filter_map(|name| std::env::var_os(name).map(|value| (name.into(), value)))
        .collect();
    variables.push(("PATH".into(), path));
    variables
}

/// Returns the variables that a program that the Rust case starts runs with: the test's own homes and toolchains, and its own `PATH`, which gives cargo.
pub(crate) fn variables() -> Vec<(OsString, OsString)> {
    kept(std::env::var_os("PATH").unwrap_or_default())
}

/// Returns the variables that a program that uv builds or runs starts with: the test's own homes and toolchains, and `PATH` with the checkout's pinned tools first, after it holds that `uv` stands among them.
pub(crate) fn with_uv() -> Vec<(OsString, OsString)> {
    kept(tools_path())
}

/// The library's wheel, which [`wheel`] builds once in a run of the tests.
pub(crate) struct Wheel {
    /// The wheel's file.
    pub(crate) file: PathBuf,
    /// The folder that holds it, which uv is told of.
    pub(crate) folder: PathBuf,
    /// The Python of the environment that built it, which unpacks it.
    pub(crate) python: PathBuf,
}

/// Returns `ran`'s standard output, where it succeeded.
///
/// # Panics
///
/// Where it did not, with what it said and `fix`.
pub(crate) fn succeeded(what: &str, ran: &Output, fix: &str) -> String {
    assert!(
        ran.status.success(),
        "{what} ended with {}: {}\n{fix}",
        ran.status,
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8(ran.stdout.clone()).unwrap()
}

/// Returns the library's wheel, built once in a run of the tests with the release's own three commands into a folder of the aid's own: an environment of the release's Python, the build's packages installed in it by their hashes, and the library's wheel built with it.
pub(crate) fn wheel() -> &'static Wheel {
    static WHEEL: OnceLock<Wheel> = OnceLock::new();
    WHEEL.get_or_init(|| {
        let (checkout, built) = (checkout(), folder("wheel"));
        let (env, wheels) = (built.join("wheel-env"), built.join("wheels"));
        let fix = "the wheel is built with the pinned `uv`, `python3` and the network (`cargo xtask doctor --install` gives `uv`)";
        let run = |what: &str, command: &mut Command| {
            let ran = command
                .current_dir(&checkout)
                .env_clear()
                .envs(with_uv())
                .output()
                .unwrap_or_else(|error| panic!("{what} did not start: {error}\n{fix}"));
            succeeded(what, &ran, fix)
        };
        let python = run(
            "package.py runtime python",
            Command::new("python3").args(["-I", "packaging/package.py", "runtime", "python"]),
        );
        run(
            "uv venv",
            Command::new("uv")
                .args(["venv", "--no-config", "--python", python.trim()])
                .arg(&env),
        );
        run(
            "uv pip install",
            Command::new("uv")
                .args(["pip", "install", "--no-config", "--python"])
                .arg(&env)
                .args(["--require-hashes", "--only-binary", ":all:", "-r"])
                .arg("packaging/wheel/build.txt"),
        );
        let python = env.join("bin/python");
        run(
            "package.py client",
            Command::new(&python)
                .args(["-I", "packaging/package.py", "client", "--out"])
                .arg(&wheels),
        );
        let file = std::fs::read_dir(&wheels)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|extension| extension == "whl"))
            .unwrap_or_else(|| panic!("no wheel in {}", wheels.display()));
        Wheel {
            file,
            folder: wheels,
            python,
        }
    })
}

/// Writes in `case`, above a project of it, the cargo configuration that patches the library in from this checkout by its path and keeps cargo offline.
pub(crate) fn patched(case: &Path) {
    let library = checkout().join("crates/sdk/sdk");
    let config = format!(
        "[patch.crates-io]\nkinegraph-sdk = {{ path = \"{}\" }}\n\n[net]\noffline = true\n",
        library.display()
    );
    std::fs::create_dir_all(case.join(".cargo")).unwrap();
    std::fs::write(case.join(".cargo/config.toml"), config).unwrap();
}
