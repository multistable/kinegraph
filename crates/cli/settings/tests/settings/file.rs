// SPDX-License-Identifier: Apache-2.0
//! The file that `--config` names: read strictly (settings §1), or not read, with its path (command line §5).

use std::cell::Cell;
use std::fs::Permissions;
use std::num::NonZeroU32;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use kinegraph_settings::{FileUnreadable, Given, Layer, NoFile, NotRead, Unread, read};
use output::{ProgramRefusal, SettingsRefused};

use crate::given::{folder, read_named, refused, settings, written};

/// A key that names nothing that this server reads is refused, with its tables' keys before it, and so is each key of a table that holds no setting, whole; a setting written as one quoted key with a dot is refused as such; each is named as TOML writes it. A setting that this server does not read yet is refused as one that it does not read.
///
/// Scenario: a file writes `moed`, a quoted key `"access.credentials"`, quoted keys `"a b"`, `"a\"b"`, `"a\\b"` and `"a\u0007b"`, tables `stor`, with `kind`, and `record`, with `keep_days`, and a table `access` with `identity_provider` and `identity_providers`, beside a `mode` that is taken.
///
/// Expected behavior:
/// - ten refusals of the file, in its order: `moed`, to be removed; `"access.credentials"`, to be written with no quotes; `"a b"`, `"a\"b"`, `"a\\b"` and `"a\u0007b"`, quoted and escaped as TOML writes them, `stor`, `record`, `access.identity_provider` and `access.identity_providers`, to be removed.
#[test]
fn a_key_that_no_setting_names_is_refused() {
    let file = r#"
mode = "development"
moed = "production"
"access.credentials" = []
"a b" = 1
"a\"b" = 1
"a\\b" = 1
"a\u0007b" = 1

[stor]
kind = "memory"

[record]
keep_days = 30

[access]
identity_provider = []
identity_providers = []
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
            removed(r#""a\"b""#),
            removed(r#""a\\b""#),
            removed(r#""a\u0007b""#),
            removed("stor"),
            removed("record"),
            removed("access.identity_provider"),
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

/// A file that is not there, that is not text, that is no TOML, or that the system refuses to read is not read, and the start says which, with the file's path, and for TOML, the place.
///
/// Scenario: `--config` names a file that is not there; a path under a file, as though it were a folder; the tests' folder; a file that is not UTF-8; a file whose second line gives a key no value; a file `mode = "😀" 😀`, whose fault comes after a character of four bytes and two UTF-16 units; and a file that no one may read, which is let be read again once it has been tried.
///
/// Expected behavior:
/// - `NoFile`, twice; `Unreadable`, as a folder; `Unreadable`, as not UTF-8; `Unreadable`, as no TOML at line 2, column 10, and nothing of what the reader of TOML says there; `Unreadable`, as no TOML at line 1, column 12, counted in code points (13 in UTF-16 units, 15 in bytes); `ReadRefused`; each with the path that was read, as the line writes it.
#[test]
fn a_file_that_is_not_read_is_said_with_its_path() {
    let not_toml = written(b"mode = \"development\"\nlisten = \n");
    let under = format!("{}/settings.toml", written(b""));
    let not_utf8 = written(b"mode = \"\xff\"");
    let wide = written("mode = \"😀\" 😀".as_bytes());
    let closed = written(b"mode = \"development\"");
    let shut = folder().join(&closed);
    std::fs::set_permissions(&shut, Permissions::from_mode(0o000)).unwrap();

    let unread = |name: &str| match read_named(Some(Path::new(name)), &[], &[]) {
        Err(NotRead::File(unread)) => unread,
        read => panic!("{name} is read: {read:?}"),
    };
    let refused = unread(&closed);
    std::fs::set_permissions(&shut, Permissions::from_mode(0o600)).unwrap();

    let at = |name: &str| folder().join(name).to_string_lossy().into_owned();
    let count = |count: u32| NonZeroU32::new(count).unwrap();
    let unreadable = Unread::Unreadable;

    for name in ["missing.toml", under.as_str()] {
        assert_eq!(unread(name), Unread::NoFile(NoFile { path: at(name) }));
    }
    assert_eq!(
        unread("."),
        unreadable(FileUnreadable::Folder { path: at(".") })
    );
    assert_eq!(
        unread(&not_utf8),
        unreadable(FileUnreadable::NotUtf8 {
            path: at(&not_utf8)
        })
    );
    assert_eq!(
        unread(&not_toml),
        unreadable(FileUnreadable::NotToml {
            path: at(&not_toml),
            line: count(2),
            column: count(10),
        })
    );
    assert_eq!(
        unread(&wide),
        unreadable(FileUnreadable::NotToml {
            path: at(&wide),
            line: count(1),
            column: count(12),
        })
    );
    assert!(matches!(
        refused,
        Unread::ReadRefused(refused) if refused.path == shut.to_string_lossy()
    ));
}

/// A line of a file that is no TOML ends at a line feed, at a carriage return and the line feed after it, or at a carriage return alone, as the check's parser ends one; `toml` chooses the place that it says.
///
/// Scenario: eight files, each no TOML:
/// - `mode = "development"\nlisten = \n`, whose second line, after a line feed, gives a key no value;
/// - `mode = "development"\r\nlisten = \r\n`, the same with each line ended by a carriage return and a line feed;
/// - `mode = "development"\r\r\nlisten = 1\n`, of whose first carriage return, alone, `toml` says the place just after it, the second;
/// - a carriage return alone in a bare line, `mode = "development"\rlisten = 1`, after a comment, `# a\rmode = "development"`, and in a multi-line string, `mode = """a\rb"""`, of each of which `toml` says the place just after it;
/// - a carriage return alone as the file's last byte, `mode = "development"\r`, of which `toml` says the place just after it, the end of the text;
/// - a carriage return alone in a one-line string, `mode = "a\rb"`, of which it says the carriage return itself.
///
/// Expected behavior:
/// - the first two are no TOML at line 2, column 10;
/// - the third, and the bare line, the comment, the multi-line string and the last byte, at line 2, column 1;
/// - the one-line string at line 1, column 10, the carriage return's.
#[test]
fn a_line_of_a_file_that_is_no_toml_ends_where_the_checks_parser_ends_one() {
    let placed = |text: &str| {
        let name = written(text.as_bytes());
        match read_named(Some(Path::new(&name)), &[], &[]) {
            Err(NotRead::File(Unread::Unreadable(FileUnreadable::NotToml {
                path: _,
                line,
                column,
            }))) => (line.get(), column.get()),
            read => panic!("{text:?} is not refused as no TOML: {read:?}"),
        }
    };

    assert_eq!(
        [
            "mode = \"development\"\nlisten = \n",
            "mode = \"development\"\r\nlisten = \r\n",
            "mode = \"development\"\r\r\nlisten = 1\n",
            "mode = \"development\"\rlisten = 1\n",
            "# a\rmode = \"development\"\n",
            "mode = \"\"\"a\rb\"\"\"\n",
            "mode = \"a\rb\"\n",
            "mode = \"development\"\r",
        ]
        .map(placed),
        [
            (2, 10),
            (2, 10),
            (2, 1),
            (2, 1),
            (2, 1),
            (2, 1),
            (1, 10),
            (2, 1)
        ]
    );
}

/// The folder that the program was started in is asked for only where the file's path is relative, and where it is gone, the file is not there, said with its path as it was written.
///
/// Scenario: `--config` names a file that keeps the store in memory, which names no file, by its absolute path, with a folder that cannot be asked for; then a relative path, with a folder that is gone.
///
/// Expected behavior:
/// - the first is read, and the folder was not asked for;
/// - the second is `NoFile`, with the path as it was written.
#[test]
fn the_folder_is_asked_for_only_for_a_relative_path() {
    let name = written(b"[store]\nkind = \"memory\"");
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
        Err(NotRead::File(Unread::NoFile(NoFile { path: name })))
    );
    assert!(asked.get());
}

/// What a start does not take is handed to the program as one refusal of the command line's: the file's reason with its details, or `settings_refused` with every setting that does not pass and their count (command line §5).
///
/// Scenario: `--config` names a file that is not there; then a file whose second line gives a key no value; then a file that writes `moed`, with `--listen` given an address and no port.
///
/// Expected behavior:
/// - the first is `no_file`, with the file's path, and its class is 3;
/// - the second is `file_unreadable`, `not_toml` at line 2, column 10, and its class is 6;
/// - the third is `settings_refused`, with the count 2 and the two refusals in their order, the file's key first, and its class is 6.
#[test]
fn what_a_start_does_not_take_is_one_refusal_of_the_program_s() {
    let not_toml = written(b"mode = \"development\"\nlisten = \n");
    let refusal = |not_read: Result<_, NotRead>| ProgramRefusal::from(not_read.unwrap_err());
    let at = |name: &str| folder().join(name).to_string_lossy().into_owned();

    let missing = refusal(read_named(Some(Path::new("missing.toml")), &[], &[]));
    let unreadable = refusal(read_named(Some(Path::new(&not_toml)), &[], &[]));
    let refused = refusal(settings(
        Some("moed = 1"),
        &[("--listen", "127.0.0.1")],
        &[],
    ));

    assert_eq!(
        missing,
        ProgramRefusal::NoFile(NoFile {
            path: at("missing.toml")
        })
    );
    assert_eq!(
        unreadable,
        ProgramRefusal::FileUnreadable(FileUnreadable::NotToml {
            path: at(&not_toml),
            line: NonZeroU32::new(2).unwrap(),
            column: NonZeroU32::new(10).unwrap(),
        })
    );
    let ProgramRefusal::SettingsRefused(SettingsRefused { count, settings }) = &refused else {
        panic!("the settings are refused as another: {refused:?}");
    };
    let named: Vec<_> = (settings.iter())
        .map(|refusal| (refusal.setting.as_str(), refusal.layer))
        .collect();
    assert_eq!(
        (*count, named),
        (2, vec![("moed", Layer::File), ("listen", Layer::Option)])
    );
    let classes =
        [&missing, &unreadable, &refused].map(|refusal| refusal.reason().code().exit_class());
    assert_eq!(classes, [3, 6, 6]);
}
