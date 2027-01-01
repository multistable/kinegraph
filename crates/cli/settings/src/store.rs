// SPDX-License-Identifier: Apache-2.0
//! Where the store is kept, as the settings of `store` say (settings §2), and what a leaf that reads them refuses of them (settings §4): a server in production whose store is not said or is in memory (2), a `sqlite` store with no file, and a setting given for a store of another kind (3), and a store's file that the server cannot read, but for one that is missing (8). Each refusal names the given setting that makes its rule apply.
//!
//! `serve`, `dev` and `migrate` take a store of each of the three kinds that the page names, an [`AnyStore`]: one that SQLite keeps, a [`Store`], or one in a Postgres database, whose own settings [`crate::postgres`] judges.

use std::path::{Path, PathBuf};

use reach::{Probed, probed};
use serde_json::{Value, json};

use crate::layer::Read;
use crate::postgres::{self, Postgres};
use crate::read::{Reading, Refused};
use crate::readable::no_folder;
use crate::table::{MODE, STORE_DATA, STORE_KIND};
use crate::takes::Takes;
use crate::{Layer, Mode, SettingRefusal};

/// Where a store that SQLite keeps is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Store {
    /// In memory: made anew at each start, and lost when the server stops.
    Memory,
    /// In a SQLite file.
    Sqlite {
        /// The file, read from the folder that the program was started in where `store.data` gives a relative path; where no layer gives it to `dev`, the default is in the project's folder. It may be missing, and whatever makes the store makes it, with the folders above it.
        data: PathBuf,
    },
}

/// Where the store is kept: a store of the kind that `store.kind` names (settings §2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnyStore {
    /// In memory or in a file, by SQLite: a `memory` store or a `sqlite` one.
    Sqlite(Store),
    /// In a Postgres database: a `postgres` store.
    Postgres(Postgres),
}

/// What `store.kind` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `memory`.
    Memory,
    /// `sqlite`.
    Sqlite,
    /// `postgres`.
    Postgres,
}

impl Kind {
    /// The three, in the order of settings §2.
    const ALL: [Self; 3] = [Self::Memory, Self::Sqlite, Self::Postgres];

    /// Returns the kind's word.
    const fn name(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Sqlite => "sqlite",
            Self::Postgres => "postgres",
        }
    }
}

impl Takes for Kind {
    const TAKES: &'static str = "`memory`, `sqlite` or `postgres`";

    fn schema() -> Value {
        json!({"enum": Self::ALL.map(Self::name)})
    }

    fn text(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == text)
    }
}

/// The settings that the store rests on, each as it was read, or refused. Production's own value of `store.kind`, and of `store.data`, is none.
pub(crate) struct Told {
    /// `store.kind`.
    kind: Result<Read<Option<Kind>>, Refused>,
    /// `store.data`.
    data: Result<Read<Option<PathBuf>>, Refused>,
    /// The settings of a `postgres` store.
    postgres: postgres::Told,
}

impl Reading<'_, '_> {
    /// Returns the settings that the store rests on, each from the last layer that gives it, or from its default. `data` is the default of `store.data`, beside which `store.kind`'s is `sqlite`; in production, where it is none, neither has one.
    pub(crate) fn store(&mut self, data: Option<PathBuf>) -> Told {
        Told {
            kind: self.given_or(&STORE_KIND, data.is_some().then_some(Kind::Sqlite)),
            data: self.given_or(&STORE_DATA, data),
            postgres: self.postgres(),
        }
    }
}

/// Returns the store that `told` says in `mode`, a file's path read from the folder that `folder` gives where it is relative, and only then; or none, where a setting that it rests on was refused, or it breaks a rule, each such refusal put in `refusals`.
pub(crate) fn store(
    told: &Told,
    mode: Option<&Read<Mode>>,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<AnyStore> {
    let Read { value: kind, layer } = *told.kind.as_ref().ok()?;
    let data = told.data.as_ref().ok();
    let before = refusals.len();
    let production = mode.filter(|mode| mode.value == Mode::Production);
    let store = match kind {
        None => {
            if let Some(mode) = production {
                let change = "Give `store.kind`, and for `sqlite` its `store.data` or for `postgres` its `store.url`: in production a server keeps its store where its settings say, and no default says where.";
                refusals.push(SettingRefusal::new(
                    MODE.name,
                    mode.layer,
                    change.to_owned(),
                ));
            }
            None
        }
        Some(Kind::Memory) => {
            if production.is_some() {
                let change = "Keep the store in `sqlite` or `postgres`, or run in `development`: a store in `memory` is lost when the server stops.";
                refusals.push(SettingRefusal::new(
                    STORE_KIND.name,
                    layer,
                    change.to_owned(),
                ));
            }
            no_file(data, Kind::Memory, refusals);
            no_database(&told.postgres, Kind::Memory, refusals);
            Some(AnyStore::Sqlite(Store::Memory))
        }
        Some(Kind::Sqlite) => {
            let store = data.and_then(|data| in_file(data, layer, folder, refusals));
            no_database(&told.postgres, Kind::Sqlite, refusals);
            store.map(AnyStore::Sqlite)
        }
        Some(Kind::Postgres) => {
            no_file(data, Kind::Postgres, refusals);
            let mode = mode.map(|mode| mode.value);
            postgres::postgres(&told.postgres, layer, mode, folder, refusals)
                .map(AnyStore::Postgres)
        }
    };
    store.filter(|_| refusals.len() == before)
}

/// Returns the `sqlite` store whose file is `data`, `store.kind` given by `kind`, its path read from the folder that `folder` gives where it is relative, and only then; or none, where no file is said or it cannot be read, the refusal put in `refusals`.
fn in_file(
    data: &Read<Option<PathBuf>>,
    kind: Layer,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<Store> {
    let Some(path) = &data.value else {
        let change =
            "Give `store.data`, the file of a `sqlite` store: in production it has no default.";
        refusals.push(SettingRefusal::new(
            STORE_KIND.name,
            kind,
            change.to_owned(),
        ));
        return None;
    };
    let data = readable_or_missing(path, data.layer, folder, refusals)?;
    Some(Store::Sqlite { data })
}

/// Puts the refusal of each setting of a `postgres` store that `told` gives in `refusals`, the store being of the kind `kept`, which has no database.
fn no_database(told: &postgres::Told, kept: Kind, refusals: &mut Vec<SettingRefusal>) {
    for (setting, layer) in told.given() {
        let (name, kept) = (setting.name, kept.name());
        let change = format!(
            "Remove `{name}`, or set `store.kind` to `postgres`: `{name}` is of a `postgres` store, and this one is in `{kept}`."
        );
        refusals.push(SettingRefusal::new(name, layer, change));
    }
}

/// Puts the refusal of `data`, `store.data` where it was read, in `refusals` where a layer gives it, the store being of the kind `kept`, which has no file.
fn no_file(data: Option<&Read<Option<PathBuf>>>, kept: Kind, refusals: &mut Vec<SettingRefusal>) {
    if let Some(data) = data
        && is_given(data.layer)
    {
        let kept = kept.name();
        let change = format!(
            "Remove `store.data`, or keep the store in `sqlite`: `store.data` is the file of a `sqlite` store, and this one is in `{kept}`."
        );
        refusals.push(SettingRefusal::new(STORE_DATA.name, data.layer, change));
    }
}

/// Returns whether a value from `layer` is given: said by a file, a variable or an option, and not by a default alone.
pub(crate) const fn is_given(layer: Layer) -> bool {
    match layer {
        Layer::File | Layer::Variable | Layer::Option => true,
        Layer::Default | Layer::Mode => false,
    }
}

/// Returns the file that `path`, given by `layer`, names, read from the folder that `folder` gives where it is relative, where it names a file that the server can read or that is missing, which whatever makes the store makes; or none, with its refusal put in `refusals`. Neither refusal repeats the path: the setting and its layer say where it is.
fn readable_or_missing(
    path: &Path,
    layer: Layer,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<PathBuf> {
    let why = match probed(path, folder) {
        Probed::Readable(file) | Probed::Missing(file) => return Some(file),
        Probed::NoFolder => {
            let change = no_folder(STORE_DATA.name);
            refusals.push(SettingRefusal::new(STORE_DATA.name, layer, change));
            return None;
        }
        Probed::Unreadable(why) => why,
    };
    let change = format!(
        "Name in `store.data` a file that this server can read, or one that is not there yet, which is made with the store: {why}."
    );
    refusals.push(SettingRefusal::new(STORE_DATA.name, layer, change));
    None
}
