// SPDX-License-Identifier: Apache-2.0
//! A server's settings, read once as it starts (settings §1): each setting's value from the last of its five layers that gives one, the file read strictly, and every refusal that the start finds, not the first alone (settings §4).
//!
//! The settings read are `mode`, `listen`, `address` and `access.credentials`. A key of the file that names another is refused, as one that no setting names. A later setting adds its row to the table, the type that its value is read into, which says what it takes, and its line in [`read`].

mod address;
mod credentials;
mod file;
mod layer;
mod read;
mod refusal;
mod rules;
mod table;
mod takes;

pub use address::Address;
pub use file::Unread;
pub use layer::Layer;
pub use read::{Given, Mode, NotRead, Settings, read};
pub use refusal::Refusal;
