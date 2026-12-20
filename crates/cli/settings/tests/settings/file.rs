// SPDX-License-Identifier: Apache-2.0
//! The file that `--config` names: read strictly (settings §1), or not read, with its path (command line §5).

use std::path::Path;

use kinegraph_settings::{Layer, NotRead, Unread};

use crate::given::{folder, read_named, refused, settings, written};

/// A key that no setting names is refused, with its tables' keys before it, and so is each key of a table that holds no setting, whole.
///
/// Scenario: a file writes `moed`, a table `store` with `kind`, a table `access` with `identity_providers`, and a quoted key `"access.credentials"`, beside a `mode` that is taken.
///
/// Expected behavior:
/// - four refusals of the file, in its order: `moed`, `access.credentials`, `store` and `access.identity_providers`, each to be removed.
#[test]
fn a_key_that_no_setting_names_is_refused() {
    let file = r#"
mode = "development"
moed = "production"
"access.credentials" = []

[store]
kind = "memory"

[access]
identity_providers = []
"#;

    let refusals = refused(settings(Some(file), &[], &[]));

    let removed = |name: &str| {
        let change = format!("Remove `{name}`: no setting has that name.");
        (name.to_owned(), Layer::File, change)
    };
    assert_eq!(
        refusals,
        [
            removed("moed"),
            removed("access.credentials"),
            removed("store"),
            removed("access.identity_providers"),
        ]
    );
}

/// A key that holds settings, written as anything but a table, is refused.
///
/// Scenario: a file writes `access = 1`.
///
/// Expected behavior:
/// - one refusal of `access`, from the file, which says to write it as a table.
#[test]
fn a_table_of_settings_written_as_a_value_is_refused() {
    let refusals = refused(settings(Some("access = 1"), &[], &[]));

    assert_eq!(
        refusals,
        [(
            "access".to_owned(),
            Layer::File,
            "Write `access` as a table, which holds its settings.".to_owned()
        )]
    );
}

/// A file that is not there, that is not text, or that is no TOML is not read, and the start says which, with the file's path.
///
/// Scenario: `--config` names a file that is not there; the tests' folder; a file that is not UTF-8; a file whose second line gives a key no value; and a file under a path whose folder is a file.
///
/// Expected behavior:
/// - `NoFile`; `Unreadable`, as a folder; `Unreadable`, as not UTF-8; `Unreadable`, as no TOML at line 2, column 10; `ReadRefused`; each with the path that was read.
#[test]
fn a_file_that_is_not_read_is_said_with_its_path() {
    let not_toml = written(b"mode = \"development\"\nlisten = \n");
    let under = format!("{}/settings.toml", written(b""));
    let not_utf8 = written(b"mode = \"\xff\"");

    let unread = |name: &str| match read_named(Some(Path::new(name)), &[], &[]) {
        Err(NotRead::File(unread)) => unread,
        read => panic!("{name} is read: {read:?}"),
    };

    assert_eq!(
        unread("missing.toml"),
        Unread::NoFile {
            path: folder().join("missing.toml")
        }
    );
    assert_eq!(
        unread("."),
        Unread::Unreadable {
            path: folder().join("."),
            why: "it is a folder".to_owned()
        }
    );
    assert_eq!(
        unread(&not_utf8),
        Unread::Unreadable {
            path: folder().join(&not_utf8),
            why: "it is not UTF-8".to_owned()
        }
    );
    let Unread::Unreadable { path, why } = unread(&not_toml) else {
        panic!("no TOML is read");
    };
    assert_eq!(path, folder().join(&not_toml));
    assert!(
        why.starts_with("it is no TOML at line 2, column 10: "),
        "{why}"
    );
    assert!(matches!(
        unread(&under),
        Unread::ReadRefused { path, .. } if path == folder().join(&under)
    ));
}
