// SPDX-License-Identifier: Apache-2.0
//! A server's settings, read once as it starts (settings §1): each setting's value from the last of its five layers that gives one, the file read strictly, and every refusal that the start finds, not the first alone (settings §4).
//!
//! The settings read are `mode`, `listen`, `address`, `store.kind`, `store.data`, `runner.kind`, seven of the nine settings under `runner.temporal`, all but `worker_deployment` and `build`, and `access.credentials`. Those that this server does not read yet, `held`, the other settings of `store`, `runner.temporal.worker_deployment` and `runner.temporal.build`, `record`, `secrets`, `agent` and `access.identity_providers`, are refused where the file writes them, as a key that names no setting is; and `store.kind` takes the kinds of store that a server keeps, `memory` and `sqlite`, and refuses `postgres` as a value that it does not take. So [`read`] and [`read_in_project`] read them, for `serve` and for `dev`. [`read_store`] reads them for `migrate`, which moves a store of each kind: its `store.kind` takes `postgres` too, and it reads the other six settings of `store`, which say where that store's database is and how it is reached. A later setting adds its row to the table, the type that its value is read into, which says what it takes, and its line in [`read`].

mod address;
mod credentials;
mod file;
mod layer;
mod postgres;
mod read;
mod readable;
mod rules;
mod runner;
mod store;
mod table;
mod takes;

pub use address::Address;
pub use file::Unread;
pub use output::{FileRefused, FileUnreadable, Layer, NoFile, SettingRefusal};
pub use postgres::{Encryption, Postgres};
pub use read::{Given, Mode, NotRead, Settings, read, read_in_project, read_store};
pub use runner::Runner;
/// Exported again, since [`Runner`] holds them.
pub use runs::{ServerTemporal, TemporalTls};
pub use store::{AnyStore, Store};
pub use table::{names, options};
