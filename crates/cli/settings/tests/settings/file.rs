// SPDX-License-Identifier: Apache-2.0
//! The file that `--config` names: read strictly (settings §1), or not read, with its path (command line §5).

use std::cell::Cell;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use kinegraph_settings::{Given, Layer, NotRead, Place, Unread, read};

use crate::given::{folder, read_named, refused, settings, written};

/// A key that names nothing that this server reads is refused, with its tables' keys before it, and so is each key of a table that holds no setting, whole; a setting written as one quoted key with a dot is refused as such, named as TOML writes it.
///
/// Scenario: a file writes `moed`, a quoted key `"access.credentials"`, a quoted key `"a b"`, a table `stor` with `kind`, and a table `access` with `identity_provider`, beside a `mode` that is taken.
///
/// Expected behavior:
/// - five refusals of the file, in its order: `moed`, to be removed; `"access.credentials"`, to be written with no quotes; `"a b"`, quoted, `stor` and `access.identity_provider`, to be removed.
#[test]
fn a_key_that_no_setting_names_is_refused() {
    let file = r#"
mode = "development"
moed = "production"
"access.credentials" = []
"a b" = 1

[stor]
kind = "memory"

[access]
identity_provider = []
"#;

    let refusals = refused(settings(Some(file), &[], &[]));

    let removed = |name: &str| {
        let change = format!("Remove `{name}`: this server reads no setting by that name.");
        (name.to_owned(), Layer::File, change)
    };
    let quoted = (
        "\"access.credentials\"".to_owned(),
        Layer::File,
        "Write `access.credentials` with no quotes, as keys joined by dots or under its table: quoted, a key with a dot is one key, which no setting has.".to_owned(),
    );
    assert_eq!(
        refusals,
        [
            removed("moed"),
            quoted,
            removed("\"a b\""),
            removed("stor"),
            removed("access.identity_provider"),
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

/// A file that is not there, that is not text, that is no TOML, or that the system refuses to read is not read, and the start says which, with the file's path, and for TOML, the place.
///
/// Scenario: `--config` names a file that is not there; a path under a file, as though it were a folder; the tests' folder; a file that is not UTF-8; a file whose second line gives a key no value; and a file that no one may read.
///
/// Expected behavior:
/// - `NoFile`, twice; `Unreadable`, as a folder; `Unreadable`, as not UTF-8; `Unreadable`, as no TOML at line 2, column 10, with that place; `ReadRefused`; each with the path that was read.
#[test]
fn a_file_that_is_not_read_is_said_with_its_path() {
    let not_toml = written(b"mode = \"development\"\nlisten = \n");
    let under = format!("{}/settings.toml", written(b""));
    let not_utf8 = written(b"mode = \"\xff\"");
    let closed = written(b"mode = \"development\"");
    std::fs::set_permissions(folder().join(&closed), Permissions::from_mode(0o000)).unwrap();

    let unread = |name: &str| match read_named(Some(Path::new(name)), &[], &[]) {
        Err(NotRead::File(unread)) => unread,
        read => panic!("{name} is read: {read:?}"),
    };

    for name in ["missing.toml", under.as_str()] {
        assert_eq!(
            unread(name),
            Unread::NoFile {
                path: folder().join(name)
            }
        );
    }
    assert_eq!(
        unread("."),
        Unread::Unreadable {
            path: folder().join("."),
            why: "it is a folder".to_owned(),
            at: None,
        }
    );
    assert_eq!(
        unread(&not_utf8),
        Unread::Unreadable {
            path: folder().join(&not_utf8),
            why: "it is not UTF-8".to_owned(),
            at: None,
        }
    );
    let Unread::Unreadable { path, why, at } = unread(&not_toml) else {
        panic!("no TOML is read");
    };
    assert_eq!(path, folder().join(&not_toml));
    assert!(
        why.starts_with("it is no TOML at line 2, column 10: "),
        "{why}"
    );
    assert_eq!(
        at,
        Some(Place {
            line: 2,
            column: 10
        })
    );
    assert!(matches!(
        unread(&closed),
        Unread::ReadRefused { path, why: _ } if path == folder().join(&closed)
    ));
}

/// The folder that the program was started in is asked for only where the file's path is relative, and where it is gone, the file is not there, said with its path as it was written.
///
/// Scenario: `--config` names a file by its absolute path, with a folder that cannot be asked for; then a relative path, with a folder that is gone.
///
/// Expected behavior:
/// - the first is read, and the folder was not asked for;
/// - the second is `NoFile`, with the path as it was written.
#[test]
fn the_folder_is_asked_for_only_for_a_relative_path() {
    let name = written(b"mode = \"development\"");
    let absolute = folder().join(&name);
    let asked = Cell::new(false);
    let gone = || {
        asked.set(true);
        None
    };
    let relative = PathBuf::from(&name);
    let [by_absolute, by_relative] = [&absolute, &relative].map(|config| Given {
        config: Some(config.as_path()),
        options: &[],
        variables: &|_| None,
        folder: &gone,
    });

    assert!(read(&by_absolute).is_ok());
    assert!(!asked.get());
    assert_eq!(
        read(&by_relative),
        Err(NotRead::File(Unread::NoFile {
            path: PathBuf::from(&name)
        }))
    );
    assert!(asked.get());
}
