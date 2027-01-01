// SPDX-License-Identifier: Apache-2.0
//! One table of a list that the file writes, such as a listed credential or an identity provider (settings §3): its keys, each read once, and each refused by the place of its table in the list.

use crate::table::Setting;
use crate::{Layer, SettingRefusal};

/// One table of the list that a setting is, and where it is in that list.
pub(crate) struct Item<'i> {
    /// The setting.
    pub(crate) setting: &'static Setting,
    /// What each table of the list is, as a refusal says it.
    pub(crate) what: &'static str,
    /// Where it is, counted from 1.
    pub(crate) ordinal: usize,
    /// Its table.
    pub(crate) table: &'i toml::Table,
}

impl Item<'_> {
    /// Returns what `read` reads of the value of the key `key`, which takes what `takes` says, or none where it is missing or `read` reads nothing of it, with a refusal in `refusals`.
    pub(crate) fn key<T>(
        &self,
        key: &str,
        read: impl Fn(&toml::Value) -> Option<T>,
        takes: &str,
        refusals: &mut Vec<SettingRefusal>,
    ) -> Option<T> {
        let Self {
            setting,
            what,
            ordinal,
            table,
        } = self;
        let value = table.get(key);
        let read = value.and_then(read);
        if read.is_none() {
            let change = match value {
                None => format!("Give {what} {ordinal} its `{key}`: {takes}."),
                Some(_) => format!("Write the `{key}` of {what} {ordinal} as {takes}."),
            };
            refusals.push(refused(setting, change));
        }
        read
    }

    /// Returns what `read` reads of the text of the key `key`, as [`Item::key`] reads a value.
    pub(crate) fn text<T>(
        &self,
        key: &str,
        read: impl Fn(&str) -> Option<T>,
        takes: &str,
        refusals: &mut Vec<SettingRefusal>,
    ) -> Option<T> {
        self.key(key, |value| value.as_str().and_then(&read), takes, refusals)
    }
}

/// Returns the refusal of `setting`, which the file alone writes, that needs `change`.
pub(crate) fn refused(setting: &Setting, change: String) -> SettingRefusal {
    SettingRefusal::new(setting.name, Layer::File, change)
}
