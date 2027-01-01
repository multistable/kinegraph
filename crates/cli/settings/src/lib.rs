// SPDX-License-Identifier: Apache-2.0
//! A server's settings, read once as it starts (settings §1): each setting's value from the last of its five layers that gives one, the file read strictly, and every refusal that the start finds, not the first alone (settings §4).
//!
//! The settings read are `mode`, `listen`, `address`, the eight of `store`, `runner.kind`, seven of the nine settings under `runner.temporal`, all but `worker_deployment` and `build`, `access.identity_providers` and `access.credentials`. Those that this server does not read yet, `held`, `runner.temporal.worker_deployment` and `runner.temporal.build`, `record`, `secrets` and `agent`, are refused where the file writes them, as a key that names no setting is; and so are the keys of an identity provider for people, `people`, `client_secret_file` and `scopes`, within its table. [`read`] reads them for `serve`, and for `migrate`, which moves the store that they name; and [`read_in_project`] for `dev`. A later setting adds its row to the table, with what it says and what it takes, the type that its value is read into, and its line in [`read`]. [`generated`] writes the schema of the file from that table.

mod address;
mod credentials;
mod file;
mod identity_providers;
mod item;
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
pub use read::{Given, Mode, NotRead, Settings, read, read_in_project};
pub use runner::Runner;
/// Exported again, since [`Runner`] holds them.
pub use runs::{ServerTemporal, TemporalTls};
pub use store::{AnyStore, Store};
pub use table::{names, options};
pub use takes::schema::generated;
