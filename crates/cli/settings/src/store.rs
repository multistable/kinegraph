// SPDX-License-Identifier: Apache-2.0
//! Where the server keeps its store, as `store.kind` and `store.data` say (settings §2), and what a start refuses of them (settings §4): a server in production whose store is not said or is in memory (2), a `sqlite` store with no file and a file given for a store of another kind (3), and a store's file that the server cannot read, but for one that is missing (8). Each refusal names the given setting that makes its rule apply.
//!
//! The third kind that the page names, `postgres`, is not kept yet: `store.kind` refuses it as a value that it does not take, and the file refuses each of its settings as a key that names no setting.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::layer::Read;
use crate::table::{MODE, STORE_DATA, STORE_KIND};
use crate::takes::Takes;
use crate::{Layer, Mode, SettingRefusal};

/// Where the server keeps its store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Store {
    /// In memory: made anew at each start, and lost when the server stops.
    Memory,
    /// In a SQLite file.
    Sqlite {
        /// The file, read from the folder that the program was started in where `store.data` gives a relative path. It may be missing, and whatever makes the store makes it, with the folders above it.
        data: PathBuf,
    },
}

/// What `store.kind` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `memory`.
    Memory,
    /// `sqlite`.
    Sqlite,
}

impl Takes for Kind {
    const TAKES: &'static str = "`memory` or `sqlite`";

    fn text(text: &str) -> Option<Self> {
        match text {
            "memory" => Some(Self::Memory),
            "sqlite" => Some(Self::Sqlite),
            _ => None,
        }
    }
}

/// The settings that the store rests on, each where it was read with no refusal. Production's own value of `store.kind` and of `store.data` is none.
pub(crate) struct Stated<'s> {
    /// `mode`.
    pub(crate) mode: Option<&'s Read<Mode>>,
    /// `store.kind`.
    pub(crate) kind: Option<&'s Read<Option<Kind>>>,
    /// `store.data`.
    pub(crate) data: Option<&'s Read<Option<PathBuf>>>,
}

/// Returns the store that `stated` says, its file's path read from the folder that `folder` gives where it is relative, and only then; or none, where a setting that it rests on was refused, or it breaks a rule, each such refusal put in `refusals`.
pub(crate) fn store(
    stated: &Stated<'_>,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<Store> {
    let kind = stated.kind?;
    let production = (stated.mode).filter(|mode| mode.value == Mode::Production);
    match kind.value {
        None => {
            if let Some(mode) = production {
                let change = "Give `store.kind`, and for `sqlite` its `store.data`: in production a server keeps its store where its settings say, and no default says where.";
                refusals.push(SettingRefusal::new(
                    MODE.name,
                    mode.layer,
                    change.to_owned(),
                ));
            }
            None
        }
        Some(Kind::Memory) => {
            let before = refusals.len();
            if production.is_some() {
                let change = "Keep the store in `sqlite`, or run in `development`: a store in `memory` is lost when the server stops.";
                refusals.push(SettingRefusal::new(
                    STORE_KIND.name,
                    kind.layer,
                    change.to_owned(),
                ));
            }
            if let Some(data) = stated.data
                && is_given(data.layer)
            {
                let change = "Remove `store.data`, or keep the store in `sqlite`: `store.data` is the file of a `sqlite` store, and this one is in `memory`.";
                refusals.push(SettingRefusal::new(
                    STORE_DATA.name,
                    data.layer,
                    change.to_owned(),
                ));
            }
            (refusals.len() == before).then_some(Store::Memory)
        }
        Some(Kind::Sqlite) => {
            let data = stated.data?;
            let Some(path) = &data.value else {
                let change = "Give `store.data`, the file of a `sqlite` store: in production it has no default.";
                refusals.push(SettingRefusal::new(
                    STORE_KIND.name,
                    kind.layer,
                    change.to_owned(),
                ));
                return None;
            };
            let data = readable(path, data.layer, folder, refusals)?;
            Some(Store::Sqlite { data })
        }
    }
}

/// Returns whether a value from `layer` is given: said by a file, a variable or an option, and not by a default alone.
const fn is_given(layer: Layer) -> bool {
    match layer {
        Layer::File | Layer::Variable | Layer::Option => true,
        Layer::Default | Layer::Mode => false,
    }
}

/// Returns the file that `path`, given by `layer`, names, read from the folder that `folder` gives where it is relative, where it names a file that the server can read or that is missing; or none, with its refusal put in `refusals`. What the path is is asked before anything is opened, so that nothing is opened that is not a regular file. Neither refusal repeats the path: the setting and its layer say where it is.
fn readable(
    path: &Path,
    layer: Layer,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<PathBuf> {
    let file = if !names_a_file(path) {
        Err("it names a folder, not a file".to_owned())
    } else if path.is_absolute() {
        Ok(path.to_owned())
    } else if let Some(folder) = folder() {
        Ok(folder.join(path))
    } else {
        let change = "Give `store.data` an absolute path, or start the server in a folder that is there: a relative path is read from the folder that the program was started in, which is gone.";
        refusals.push(SettingRefusal::new(
            STORE_DATA.name,
            layer,
            change.to_owned(),
        ));
        return None;
    };
    let why = match file {
        Ok(file) => match std::fs::metadata(&file) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Some(file),
            Err(error) => format!("it is not read: {error}"),
            Ok(metadata) if metadata.is_dir() => "it is a folder".to_owned(),
            Ok(metadata) if !metadata.is_file() => "it is not a file".to_owned(),
            Ok(_) => match std::fs::File::open(&file) {
                Ok(_) => return Some(file),
                Err(error) => format!("it is not read: {error}"),
            },
        },
        Err(why) => why,
    };
    let change = format!(
        "Name in `store.data` a file that this server can read, or one that is not there yet, which is made with the store: {why}."
    );
    refusals.push(SettingRefusal::new(STORE_DATA.name, layer, change));
    None
}

/// Returns whether `path`'s text names a file: whether its last part, after its last separator, is a name, and not empty, `.` or `..`, each of which names a folder.
fn names_a_file(path: &Path) -> bool {
    let text = path.as_os_str().as_encoded_bytes();
    let last = (text.rsplit(|byte| std::path::is_separator(char::from(*byte)))).next();
    !matches!(last, None | Some(b"" | b"." | b".."))
}
