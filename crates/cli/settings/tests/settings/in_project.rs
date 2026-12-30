// SPDX-License-Identifier: Apache-2.0
//! The settings of `dev` over a project's folder (project §5): where no layer gives `store.data`, its default lies in the project's folder; a `store.data` that a layer gives is read from the folder that the program was started in, as every path is (settings §1).

use std::ffi::OsString;
use std::path::PathBuf;

use kinegraph_settings::{AnyStore, Given, NotRead, Settings, Store, read_in_project};

use crate::given::{folder, read_in};

/// Returns the folder of the project that the cases give `dev`, under the tests' folder, which stands for the one that the program was started in.
fn project() -> PathBuf {
    folder().join("project")
}

/// Returns the settings of `dev` over [`project`], started in the tests' folder, with the variables `variables`.
fn in_project(variables: &[(&str, &str)]) -> Result<Settings, NotRead> {
    let variables = |name: &str| {
        (variables.iter())
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| OsString::from(value))
    };
    let given = Given {
        config: None,
        options: &[],
        variables: &variables,
        folder: &|| Some(folder()),
    };
    read_in_project(&given, &project())
}

/// Returns the store of the settings that `read` gives, which SQLite keeps.
///
/// # Panics
///
/// Where the settings are not read, or the store is in Postgres.
fn kept(read: Result<Settings, NotRead>) -> Store {
    match read {
        Ok(settings) => match settings.store() {
            AnyStore::Sqlite(store) => store.clone(),
            AnyStore::Postgres(postgres) => panic!("the store is in Postgres: {postgres:?}"),
        },
        Err(not_read) => panic!("the settings are not read: {not_read:?}"),
    }
}

/// Where no layer gives `store.data`, `dev` keeps its store's file in the project's folder, and not in the folder that the program was started in.
///
/// Scenario: `dev`'s settings are read over a project's folder under the tests' folder, which stands for the one that the program was started in, with no file, no variable and no option.
///
/// Expected behavior:
/// - the store is in SQLite, in `.kinegraph/dev.db` under the project's folder.
#[test]
fn with_no_store_file_given_dev_keeps_its_store_in_the_project_s_folder() {
    let store = kept(in_project(&[]));

    assert_eq!(
        store,
        Store::Sqlite {
            data: project().join(".kinegraph/dev.db")
        }
    );
}

/// A relative `store.data` that a layer gives to `dev` is read from the folder that the program was started in, as `read` reads it, and not from the project's folder.
///
/// Scenario: `dev`'s settings are read over a project's folder under the tests' folder, with `KINEGRAPH_STORE_DATA` set to `kept/dev.db`; then the same variable is read by `read`, as `serve` reads it.
///
/// Expected behavior:
/// - `dev`'s store is in SQLite, in `kept/dev.db` under the tests' folder;
/// - `serve`'s is the same.
#[test]
fn a_relative_store_file_given_to_dev_is_read_from_the_folder_it_was_started_in() {
    let variables = [("KINEGRAPH_STORE_DATA", "kept/dev.db")];

    let developing = kept(in_project(&variables));
    let serving = kept(read_in(&|| Some(folder()), None, &[], &variables));

    assert_eq!(
        developing,
        Store::Sqlite {
            data: folder().join("kept/dev.db")
        }
    );
    assert_eq!(serving, developing);
}
