// SPDX-License-Identifier: Apache-2.0
//! Where the store is kept, as the settings of `store` say (settings §2), and what a leaf that reads them refuses of them (settings §4): a server in production whose store is not said or is in memory (2), a `sqlite` store with no file, and a setting given for a store of another kind (3), and a store's file that the server cannot read, but for one that is missing (8). Each refusal names the given setting that makes its rule apply.
//!
//! A server keeps its store in memory or in a SQLite file, a [`Store`]: its `store.kind` refuses `postgres`, the third kind that the page names, as a value that it does not take, and its file refuses each setting of that kind as a key that names no setting. `migrate` takes a store of each of the three, an [`AnyStore`], and reads the settings of a `postgres` store too, which [`crate::postgres`] judges.

use std::path::{Path, PathBuf};

use reach::{Probed, probed};

use crate::layer::Read;
use crate::postgres::{self, Postgres};
use crate::read::{Reading, Refused};
use crate::readable::no_folder;
use crate::table::{MODE, POSTGRES, STORE_DATA, STORE_KIND, Setting};
use crate::takes::Takes;
use crate::{Layer, Mode, SettingRefusal};

/// Where the server keeps its store.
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

/// Where `migrate` finds the store that it moves: in a store of any kind that `store.kind` names (settings §2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnyStore {
    /// A store of a kind in which a server keeps one.
    Served(Store),
    /// In a Postgres database.
    Postgres(Postgres),
}

/// What `store.kind` says to a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `memory`.
    Memory,
    /// `sqlite`.
    Sqlite,
}

impl Kind {
    /// Returns the kind's word.
    const fn name(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Sqlite => "sqlite",
        }
    }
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

/// What `store.kind` says to a leaf that takes a store of every kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AnyKind {
    /// A kind in which a server keeps its store.
    Served(Kind),
    /// `postgres`.
    Postgres,
}

impl Takes for AnyKind {
    const TAKES: &'static str = "`memory`, `sqlite` or `postgres`";

    fn text(text: &str) -> Option<Self> {
        match text {
            "postgres" => Some(Self::Postgres),
            _ => Kind::text(text).map(Self::Served),
        }
    }
}

/// A store as one reading of the settings ends in it: which settings the reading takes, and what it refuses of them. A server's reading ends in a [`Store`], and `migrate`'s in an [`AnyStore`].
pub(crate) trait Stored: Sized {
    /// The settings that the store rests on, each as it was read, or refused.
    type Told;

    /// Returns whether the reading takes `setting`. The file refuses the key of one that it does not take, as a key that names no setting.
    fn reads(setting: &Setting) -> bool;

    /// Returns the settings that the store rests on, each from the last layer that gives it, or from its default. `data` is the default of `store.data`, beside which `store.kind`'s is `sqlite`; in production, where it is none, neither has one.
    fn told(reading: &mut Reading<'_, '_>, data: Option<PathBuf>) -> Self::Told;

    /// Returns the store that `told` says in `mode`, a file's path read from the folder that `folder` gives where it is relative, and only then; or none, where a setting that it rests on was refused, or it breaks a rule, each such refusal put in `refusals`.
    fn stored(
        told: &Self::Told,
        mode: Option<&Read<Mode>>,
        folder: &dyn Fn() -> Option<PathBuf>,
        refusals: &mut Vec<SettingRefusal>,
    ) -> Option<Self>;
}

/// `store.kind`, as `K` takes it, and `store.data`, each where it was read, or refused. Production's own value of each is none.
pub(crate) struct Told<K> {
    /// `store.kind`.
    kind: Result<Read<Option<K>>, Refused>,
    /// `store.data`.
    data: Result<Read<Option<PathBuf>>, Refused>,
}

impl<K: Takes> Told<K> {
    /// Returns the two as `reading` reads them, `sqlite` and `data` their defaults, or neither with one where `data` is none.
    fn read(reading: &mut Reading<'_, '_>, sqlite: K, data: Option<PathBuf>) -> Self {
        Self {
            kind: reading.given_or(&STORE_KIND, data.is_some().then_some(sqlite)),
            data: reading.given_or(&STORE_DATA, data),
        }
    }
}

impl Stored for Store {
    type Told = Told<Kind>;

    fn reads(setting: &Setting) -> bool {
        !POSTGRES.contains(&setting)
    }

    fn told(reading: &mut Reading<'_, '_>, data: Option<PathBuf>) -> Self::Told {
        Told::read(reading, Kind::Sqlite, data)
    }

    fn stored(
        told: &Self::Told,
        mode: Option<&Read<Mode>>,
        folder: &dyn Fn() -> Option<PathBuf>,
        refusals: &mut Vec<SettingRefusal>,
    ) -> Option<Self> {
        let kind = told.kind.as_ref().ok()?;
        store(kind, told.data.as_ref().ok(), mode, folder, refusals)
    }
}

impl Stored for AnyStore {
    type Told = (Told<AnyKind>, postgres::Told);

    fn reads(_: &Setting) -> bool {
        true
    }

    fn told(reading: &mut Reading<'_, '_>, data: Option<PathBuf>) -> Self::Told {
        let kept = Told::read(reading, AnyKind::Served(Kind::Sqlite), data);
        (kept, reading.postgres())
    }

    fn stored(
        (kept, told): &Self::Told,
        mode: Option<&Read<Mode>>,
        folder: &dyn Fn() -> Option<PathBuf>,
        refusals: &mut Vec<SettingRefusal>,
    ) -> Option<Self> {
        let Read { value: kind, layer } = *kept.kind.as_ref().ok()?;
        let data = kept.data.as_ref().ok();
        let before = refusals.len();
        let served = |value, refusals: &mut Vec<SettingRefusal>| {
            store(&Read { value, layer }, data, mode, folder, refusals).map(Self::Served)
        };
        let stored = match kind {
            None => served(None, refusals),
            Some(AnyKind::Served(kind)) => {
                let stored = served(Some(kind), refusals);
                for (setting, layer) in told.given() {
                    let (name, kept) = (setting.name, kind.name());
                    let change = format!(
                        "Remove `{name}`, or set `store.kind` to `postgres`: `{name}` is of a `postgres` store, and this one is in `{kept}`."
                    );
                    refusals.push(SettingRefusal::new(name, layer, change));
                }
                stored
            }
            Some(AnyKind::Postgres) => {
                no_file(data, "postgres", refusals);
                let mode = mode.map(|mode| mode.value);
                postgres::postgres(told, layer, mode, folder, refusals).map(Self::Postgres)
            }
        };
        stored.filter(|_| refusals.len() == before)
    }
}

/// Returns the store that `kind` and `data`, `store.data` where it was read, say in `mode`, its file's path read from the folder that `folder` gives where it is relative, and only then; or none, where `store.data` was refused and the store rests on it, or a rule is broken, each such refusal put in `refusals`.
fn store(
    kind: &Read<Option<Kind>>,
    data: Option<&Read<Option<PathBuf>>>,
    mode: Option<&Read<Mode>>,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<Store> {
    let production = mode.filter(|mode| mode.value == Mode::Production);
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
            no_file(data, Kind::Memory.name(), refusals);
            (refusals.len() == before).then_some(Store::Memory)
        }
        Some(Kind::Sqlite) => {
            let data = data?;
            let Some(path) = &data.value else {
                let change = "Give `store.data`, the file of a `sqlite` store: in production it has no default.";
                refusals.push(SettingRefusal::new(
                    STORE_KIND.name,
                    kind.layer,
                    change.to_owned(),
                ));
                return None;
            };
            let data = readable_or_missing(path, data.layer, folder, refusals)?;
            Some(Store::Sqlite { data })
        }
    }
}

/// Puts the refusal of `data`, `store.data` where it was read, in `refusals` where a layer gives it, the store being in `kept`, a kind that has no file.
fn no_file(data: Option<&Read<Option<PathBuf>>>, kept: &str, refusals: &mut Vec<SettingRefusal>) {
    if let Some(data) = data
        && is_given(data.layer)
    {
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
