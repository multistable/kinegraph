// SPDX-License-Identifier: Apache-2.0
//! The file that `--config` names: read as TOML, as the runtime reads one, and walked strictly, so that a key that no setting names is refused (settings §1).
//!
//! A key and a path are texts that the caller gave, so each is cut where a refusal holds it, as a line carries such a text (command line §10).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use cli_runtime::NotText;
use output::{FileRefused, FileUnreadable, NoFile};
use toml::Value;

use crate::table::{SETTINGS, Setting};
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

impl From<NotText> for Unread {
    /// Returns why the file is not read, where it gives no text.
    fn from(not_text: NotText) -> Self {
        match not_text {
            NotText::NoFile(no_file) => Self::NoFile(no_file),
            NotText::ReadRefused(refused) => Self::ReadRefused(refused),
            NotText::Unreadable(details) => Self::Unreadable(details),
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

/// Returns what the file `named` writes for each setting that `reads` says is read, its path read from the folder that `folder` gives where it is relative, and only then, with a refusal in `refusals` for each key that names no such setting.
///
/// # Errors
///
/// [`Unread`] where the file is not there, the system refuses to read it, or it is no text of TOML.
pub(crate) fn written(
    named: &Path,
    folder: &dyn Fn() -> Option<PathBuf>,
    reads: fn(&Setting) -> bool,
    refusals: &mut Vec<SettingRefusal>,
) -> Result<Written, Unread> {
    let Some(path) = cli_runtime::resolved(named, folder) else {
        let path = cli_runtime::cut_path(named);
        return Err(Unread::NoFile(NoFile { path }));
    };
    let table = cli_runtime::file_toml(&path)?;
    let mut written = Written::default();
    walk(table, "", reads, &mut written, refusals);
    Ok(written)
}

/// Puts the value of each key of `table` that names a setting that `reads` says is read, its tables' keys before it in `within`, into `written`, walks each table that holds settings, and refuses each other key, named as the file writes it.
fn walk(
    table: toml::Table,
    within: &str,
    reads: fn(&Setting) -> bool,
    written: &mut Written,
    refusals: &mut Vec<SettingRefusal>,
) {
    for (key, value) in table {
        let name = if within.is_empty() {
            key.clone()
        } else {
            format!("{within}.{key}")
        };
        let change = match Key::named(&name, &key, reads) {
            Key::Setting(setting) => {
                written.0.insert(setting, value);
                continue;
            }
            Key::Table => match value {
                Value::Table(inner) => {
                    walk(inner, &name, reads, written, refusals);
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

/// What a key of the file names, of the settings that are read.
enum Key {
    /// A setting, by its name.
    Setting(&'static str),
    /// A table that holds settings.
    Table,
    /// A setting or a table of settings, written as one quoted key with a dot.
    Quoted,
    /// Nothing that is read.
    Other,
}

impl Key {
    /// Returns what the key `key` names, whose name is `name` with its tables' keys before it, of the settings that `reads` says are read. A key that holds a dot, which only quotes can write, is one key, and names no setting.
    fn named(name: &str, key: &str, reads: fn(&Setting) -> bool) -> Self {
        let holds =
            |setting: &str| (setting.strip_prefix(name)).is_some_and(|rest| rest.starts_with('.'));
        let read = || SETTINGS.iter().filter(|setting| reads(setting));
        let names = read().find(|setting| setting.name == name);
        let is_table = read().any(|setting| holds(setting.name));
        if key.contains('.') {
            if names.is_some() || is_table {
                Self::Quoted
            } else {
                Self::Other
            }
        } else if let Some(setting) = names {
            Self::Setting(setting.name)
        } else if is_table {
            Self::Table
        } else {
            Self::Other
        }
    }
}
