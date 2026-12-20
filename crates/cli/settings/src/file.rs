// SPDX-License-Identifier: Apache-2.0
//! The file that `--config` names: read as TOML, and walked strictly, so that a key that no setting names is refused (settings §1).

use std::collections::BTreeMap;
use std::fmt;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::table::SETTINGS;
use crate::{Layer, Refusal};

/// Why the file that `--config` names is not read (command line §5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// It is not there: `no_file`.
    NoFile {
        /// Its path, as the system resolves it.
        path: PathBuf,
    },
    /// The system refuses to read it: `read_refused`.
    ReadRefused {
        /// Its path, as the system resolves it.
        path: PathBuf,
        /// What the system says.
        why: String,
    },
    /// It is not text, since it is a folder or is not UTF-8, or it is no TOML: `file_unreadable`.
    Unreadable {
        /// Its path, as the system resolves it.
        path: PathBuf,
        /// Which of these, and for TOML, where.
        why: String,
    },
}

impl fmt::Display for Unread {
    /// Writes why the file is not read, with its path, on one line.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFile { path } => write!(formatter, "no file is at `{}`", path.display()),
            Self::ReadRefused { path, why } => {
                write!(formatter, "`{}` is not read: {why}", path.display())
            }
            Self::Unreadable { path, why } => {
                write!(formatter, "`{}` is unreadable: {why}", path.display())
            }
        }
    }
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

/// Returns what the file `named` writes for each setting, its path read from `folder` where it is relative, with a refusal in `refusals` for each key that names no setting.
///
/// # Errors
///
/// [`Unread`] where the file is not there, the system refuses to read it, or it is no text of TOML.
pub(crate) fn written(
    named: &Path,
    folder: &Path,
    refusals: &mut Vec<Refusal>,
) -> Result<Written, Unread> {
    let path = folder.join(named);
    if path.is_dir() {
        let why = "it is a folder".to_owned();
        return Err(Unread::Unreadable { path, why });
    }
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Err(Unread::NoFile { path }),
        Err(error) => {
            let why = error.to_string();
            return Err(Unread::ReadRefused { path, why });
        }
    };
    let Ok(text) = String::from_utf8(bytes) else {
        let why = "it is not UTF-8".to_owned();
        return Err(Unread::Unreadable { path, why });
    };
    let table = match toml::from_str::<toml::Table>(&text) {
        Ok(table) => table,
        Err(error) => {
            let why = not_toml(&text, &error);
            return Err(Unread::Unreadable { path, why });
        }
    };
    let mut written = Written::default();
    walk(table, "", &mut written, refusals);
    Ok(written)
}

/// Returns why `text` is no TOML, and where, as `error` says: its line and its column, each counted from 1.
fn not_toml(text: &str, error: &toml::de::Error) -> String {
    let at = error.span().map_or(0, |span| span.start);
    let before = text.get(..at).unwrap_or_default();
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count()
        + 1;
    let message = error.message().trim_end();
    format!("it is no TOML at line {line}, column {column}: {message}")
}

/// Puts the value of each key of `table` that names a setting, its tables' keys before it in `within`, into `written`, walks each table that holds settings, and refuses each other key.
fn walk(table: toml::Table, within: &str, written: &mut Written, refusals: &mut Vec<Refusal>) {
    for (key, value) in table {
        let name = if within.is_empty() {
            key.clone()
        } else {
            format!("{within}.{key}")
        };
        let change = match (Key::named(&name, &key), value) {
            (Key::Setting(setting), value) => {
                written.0.insert(setting, value);
                continue;
            }
            (Key::Table, toml::Value::Table(inner)) => {
                walk(inner, &name, written, refusals);
                continue;
            }
            (Key::Table, _) => format!("Write `{name}` as a table, which holds its settings."),
            (Key::Other, _) => format!("Remove `{name}`: no setting has that name."),
        };
        refusals.push(Refusal::new(&name, Layer::File, change));
    }
}

/// What a key of the file names.
enum Key {
    /// A setting, by its name.
    Setting(&'static str),
    /// A table that holds settings.
    Table,
    /// Nothing.
    Other,
}

impl Key {
    /// Returns what the key `key` names, whose name is `name` with its tables' keys before it. A key that holds a dot, which only quotes can write, names nothing.
    fn named(name: &str, key: &str) -> Self {
        let holds =
            |setting: &str| (setting.strip_prefix(name)).is_some_and(|rest| rest.starts_with('.'));
        if key.contains('.') {
            Self::Other
        } else if let Some(setting) = SETTINGS.iter().find(|setting| setting.name == name) {
            Self::Setting(setting.name)
        } else if SETTINGS.iter().any(|setting| holds(setting.name)) {
            Self::Table
        } else {
            Self::Other
        }
    }
}
