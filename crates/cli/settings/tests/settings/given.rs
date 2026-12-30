// SPDX-License-Identifier: Apache-2.0
//! A start's settings read as the tests give them: a file written for the test, options and variables.

use std::ffi::OsString;
use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use kinegraph_settings::{
    AnyStore, Given, Layer, NotRead, Settings, read, read_in_project, read_store,
};

/// The variables of a `sqlite` store whose file is not in the tests' folder, which a start makes no refusal of: a server in production is given them, since it states its store (settings §4).
pub(crate) const SQLITE: [(&str, &str); 2] = [
    ("KINEGRAPH_STORE_KIND", "sqlite"),
    ("KINEGRAPH_STORE_DATA", "production.db"),
];

/// One listed credential, as the file writes it, which a server in production is given, since one that lists none is refused (settings §4).
pub(crate) const CREDENTIAL: &str = r#"
[[access.credentials]]
name = "ci"
role = "operator"
space = "north"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
"#;

/// How many files the tests have written so far, so that each has a name of its own.
static WRITTEN: AtomicUsize = AtomicUsize::new(0);

/// Returns the folder that the tests write their files in, which they read as the folder that the program was started in.
pub(crate) fn folder() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("settings")
}

/// Writes `bytes` to a file of its own in [`folder`], and returns its name there.
pub(crate) fn written(bytes: &[u8]) -> String {
    let name = format!(
        "{}-{}.toml",
        std::process::id(),
        WRITTEN.fetch_add(1, Ordering::Relaxed)
    );
    std::fs::create_dir_all(folder()).unwrap();
    let path = folder().join(&name);
    if path.exists() {
        std::fs::remove_file(&path).unwrap();
    }
    std::fs::write(path, bytes).unwrap();
    name
}

/// Returns the settings of a start that is given a file that holds `text`, where there is one, by its name in [`folder`], the options `options` and the variables `variables`.
pub(crate) fn settings(
    text: Option<&str>,
    options: &[(&str, &str)],
    variables: &[(&str, &str)],
) -> Result<Settings, NotRead> {
    let name = text.map(|text| written(text.as_bytes()));
    read_named(name.as_deref().map(Path::new), options, variables)
}

/// Returns the settings of a start whose `--config` names `config`, with the options `options` and the variables `variables`.
pub(crate) fn read_named(
    config: Option<&Path>,
    options: &[(&str, &str)],
    variables: &[(&str, &str)],
) -> Result<Settings, NotRead> {
    read_in(&|| Some(folder()), config, options, variables)
}

/// Returns the settings of a start whose `--config` names `config`, with the options `options` and the variables `variables`, the folder that the program was started in being what `folder` gives.
pub(crate) fn read_in(
    folder: &dyn Fn() -> Option<PathBuf>,
    config: Option<&Path>,
    options: &[(&str, &str)],
    variables: &[(&str, &str)],
) -> Result<Settings, NotRead> {
    let variables = |name: &str| {
        (variables.iter())
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| OsString::from(value))
    };
    let given = Given {
        config,
        options,
        variables: &variables,
        folder,
    };
    read(&given)
}

/// Returns the store that `migrate` moves, given the file that `text` holds, where it holds one, with the options `options` and the variables `variables`, the folder that the program was started in being what `folder` gives.
pub(crate) fn store_in(
    folder: &dyn Fn() -> Option<PathBuf>,
    text: Option<&str>,
    options: &[(&str, &str)],
    variables: &[(&str, &str)],
) -> Result<AnyStore, NotRead> {
    let file = text.map(|text| self::folder().join(written(text.as_bytes())));
    let variables = |name: &str| {
        (variables.iter())
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| OsString::from(value))
    };
    let given = Given {
        config: file.as_deref(),
        options,
        variables: &variables,
        folder,
    };
    read_store(&given)
}

/// Returns the settings of a start that serves in development alone, as `dev` does, given the file that `text` holds, where it holds one, with the options `options` and the variables `variables`.
pub(crate) fn in_development(
    text: Option<&str>,
    options: &[(&str, &str)],
    variables: &[(&str, &str)],
) -> Result<Settings, NotRead> {
    let name = text.map(|text| written(text.as_bytes()));
    let variables = |name: &str| {
        (variables.iter())
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| OsString::from(value))
    };
    let given = Given {
        config: name.as_deref().map(Path::new),
        options,
        variables: &variables,
        folder: &|| Some(folder()),
    };
    read_in_project(&given, &folder())
}

/// Returns each refusal of `read` as its setting, its layer and its change, in their order.
///
/// # Panics
///
/// Where the settings are read, or the file is not.
pub(crate) fn refused<S: Debug>(read: Result<S, NotRead>) -> Vec<(String, Layer, String)> {
    let Err(NotRead::Refused(refusals)) = read else {
        panic!("the settings are not refused: {read:?}");
    };
    (refusals.into_iter())
        .map(|refusal| (refusal.setting, refusal.layer, refusal.change))
        .collect()
}

/// Returns each refusal of `read` as its setting and its layer, in their order.
///
/// # Panics
///
/// Where the settings are read, or the file is not.
pub(crate) fn named<S: Debug>(read: Result<S, NotRead>) -> Vec<(String, Layer)> {
    (refused(read).into_iter())
        .map(|(setting, layer, _)| (setting, layer))
        .collect()
}
