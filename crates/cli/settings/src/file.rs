// SPDX-License-Identifier: Apache-2.0
//! The file that `--config` names: read as TOML, and walked strictly, so that a key that no setting names is refused (settings §1).
//!
//! A key and a path are texts that the caller gave, so each is cut where a refusal holds it, as a line carries such a text (command line §10).

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use number::counted;
use output::{FileRefused, FileUnreadable, NoFile};
use toml::Value;

use crate::table::SETTINGS;
use crate::{Layer, SettingRefusal};

/// Why the file that `--config` names is not read (command line §5): the details of the line's reason, so that the page's words of `why` stand once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// It is not there, or the path to it is no folder's, or a relative path is read from a folder that is gone: `no_file`, its path as it was written where the folder is gone.
    NoFile(NoFile),
    /// The system refuses to read it: `read_refused`.
    ReadRefused(FileRefused),
    /// It is not text, since it is a folder or is not UTF-8, or it is no TOML: `file_unreadable`, with the place where it stops being TOML. What the reader of TOML says there is not kept: the place is the caller's to read.
    Unreadable(FileUnreadable),
}

/// Returns a path as the line writes it: cut as a text that the caller gave (command line §10).
fn written_as(path: &Path) -> String {
    cli_runtime::cut(&path.to_string_lossy())
}

/// The value that the file writes for each setting, by its name.
#[derive(Debug, Default)]
pub(crate) struct Written(BTreeMap<&'static str, toml::Value>);

impl Written {
    /// Returns, once, the value that the file writes for the setting `name`, where it writes one.
    pub(crate) fn take(&mut self, name: &str) -> Option<toml::Value> {
        self.0.remove(name)
    }
}

/// Returns what the file `named` writes for each setting, its path read from the folder that `folder` gives where it is relative, and only then, with a refusal in `refusals` for each key that names no setting.
///
/// # Errors
///
/// [`Unread`] where the file is not there, the system refuses to read it, or it is no text of TOML.
pub(crate) fn written(
    named: &Path,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Result<Written, Unread> {
    let path = if named.is_absolute() {
        named.to_owned()
    } else {
        let Some(folder) = folder() else {
            let path = written_as(named);
            return Err(Unread::NoFile(NoFile { path }));
        };
        folder.join(named)
    };
    if path.is_dir() {
        let path = written_as(&path);
        return Err(Unread::Unreadable(FileUnreadable::Folder { path }));
    }
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            let path = written_as(&path);
            return Err(Unread::NoFile(NoFile { path }));
        }
        Err(error) => {
            let (path, why) = (written_as(&path), error.to_string());
            return Err(Unread::ReadRefused(FileRefused { path, why }));
        }
    };
    let Ok(text) = String::from_utf8(bytes) else {
        let path = written_as(&path);
        return Err(Unread::Unreadable(FileUnreadable::NotUtf8 { path }));
    };
    let table = match toml::from_str::<toml::Table>(&text) {
        Ok(table) => table,
        Err(error) => return Err(not_toml(written_as(&path), &text, &error)),
    };
    let mut written = Written::default();
    walk(table, "", &mut written, refusals);
    Ok(written)
}

/// Returns why the file at `path`, whose text is `text`, is no TOML: where it stops being TOML, as `error` says, its line and its column each counted from 1, the column in code points (types §3), a line ending, as the check's parser ends one, at a line feed, at a carriage return and the line feed after it, or at a carriage return alone.
fn not_toml(path: String, text: &str, error: &toml::de::Error) -> Unread {
    let offset = error.span().map_or(0, |span| span.start);
    let before = text.get(..offset).unwrap_or_default();
    let (mut line, mut column) = (1, 1);
    for (index, character) in before.char_indices() {
        match character {
            // The line feed after it ends the line.
            '\r' if text.as_bytes().get(index + 1) == Some(&b'\n') => {}
            '\n' | '\r' => {
                line += 1;
                column = 1;
            }
            _ => column += 1,
        }
    }
    Unread::Unreadable(FileUnreadable::NotToml {
        path,
        line: counted(line),
        column: counted(column),
    })
}

/// Puts the value of each key of `table` that names a setting, its tables' keys before it in `within`, into `written`, walks each table that holds settings, and refuses each other key, named as the file writes it.
fn walk(
    table: toml::Table,
    within: &str,
    written: &mut Written,
    refusals: &mut Vec<SettingRefusal>,
) {
    for (key, value) in table {
        let name = if within.is_empty() {
            key.clone()
        } else {
            format!("{within}.{key}")
        };
        let change = match Key::named(&name, &key) {
            Key::Setting(setting) => {
                written.0.insert(setting, value);
                continue;
            }
            Key::Table => match value {
                Value::Table(inner) => {
                    walk(inner, &name, written, refusals);
                    continue;
                }
                Value::String(_)
                | Value::Integer(_)
                | Value::Float(_)
                | Value::Boolean(_)
                | Value::Datetime(_)
                | Value::Array(_) => {
                    format!("Write `{name}` as a table, which holds its settings.")
                }
            },
            Key::Quoted => format!(
                "Write `{name}` with no quotes, as keys joined by dots or under its table: quoted, a key with a dot is one key, which no setting has."
            ),
            Key::Other => {
                let written = cli_runtime::cut(&as_written(within, &key));
                format!("Remove `{written}`: this server reads no setting by that name.")
            }
        };
        refusals.push(SettingRefusal::new(
            &cli_runtime::cut(&as_written(within, &key)),
            Layer::File,
            change,
        ));
    }
}

/// Returns the name of the key `key` within the tables `within`, as TOML writes it: `key` bare where it can be, and quoted where it cannot.
pub(crate) fn as_written(within: &str, key: &str) -> String {
    let bare = !key.is_empty()
        && (key.chars()).all(|char| char.is_ascii_alphanumeric() || char == '-' || char == '_');
    let key = if bare {
        key.to_owned()
    } else {
        let escaped: String = (key.chars())
            .map(|char| match char {
                '"' => "\\\"".to_owned(),
                '\\' => "\\\\".to_owned(),
                char if char.is_control() => format!("\\u{:04X}", u32::from(char)),
                char => char.to_string(),
            })
            .collect();
        format!("\"{escaped}\"")
    };
    if within.is_empty() {
        key
    } else {
        format!("{within}.{key}")
    }
}

/// What a key of the file names.
enum Key {
    /// A setting, by its name.
    Setting(&'static str),
    /// A table that holds settings.
    Table,
    /// A setting or a table of settings, written as one quoted key with a dot.
    Quoted,
    /// Nothing that this server reads.
    Other,
}

impl Key {
    /// Returns what the key `key` names, whose name is `name` with its tables' keys before it. A key that holds a dot, which only quotes can write, is one key, and names no setting.
    fn named(name: &str, key: &str) -> Self {
        let holds =
            |setting: &str| (setting.strip_prefix(name)).is_some_and(|rest| rest.starts_with('.'));
        let names = SETTINGS.iter().find(|setting| setting.name == name);
        if key.contains('.') {
            if names.is_some() || SETTINGS.iter().any(|setting| holds(setting.name)) {
                Self::Quoted
            } else {
                Self::Other
            }
        } else if let Some(setting) = names {
            Self::Setting(setting.name)
        } else if SETTINGS.iter().any(|setting| holds(setting.name)) {
            Self::Table
        } else {
            Self::Other
        }
    }
}
