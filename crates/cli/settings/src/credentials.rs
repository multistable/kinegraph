// SPDX-License-Identifier: Apache-2.0
//! The listed credentials, as the file writes them (settings §3), and what a start refuses of them (principals §6).

use std::str::FromStr as _;

use access::{Role, Space};
use principals::{Listed, ListedCredential, Repeated, Spaces};

use crate::file::as_written;
use crate::table::CREDENTIALS;
use crate::{Layer, SettingRefusal};

/// The keys of a credential's table, each once.
const KEYS: [&str; 4] = ["name", "role", "space", "sha256"];

/// What a credential's `space` takes.
const SPACE: &str = "a space's name, or `\"*\"` for every space";

/// What a credential's `sha256` takes.
const SHA256: &str =
    "the SHA-256 of the credential as it is presented, in 64 lower-case hexadecimal digits";

/// Returns the credentials that `value` lists, in its order, or none where any of them is refused, with each refusal in `refusals`: those of each credential's keys, then those of two that may not stand together (principals §6.4), which [`Listed`] finds.
pub(crate) fn read(value: &toml::Value, refusals: &mut Vec<SettingRefusal>) -> Option<Listed> {
    let before = refusals.len();
    let Some(items) = value.as_array() else {
        let change =
            "Write `access.credentials` as a list of tables, each under `[[access.credentials]]`.";
        refusals.push(refused(change.to_owned()));
        return None;
    };
    let read: Vec<(usize, ListedCredential)> = (1..)
        .zip(items)
        .filter_map(|(ordinal, item)| Some((ordinal, credential(ordinal, item, refusals)?)))
        .collect();
    let (ordinals, credentials): (Vec<usize>, Vec<ListedCredential>) = read.into_iter().unzip();
    let listed = Listed::new(credentials).map_err(|repeats| {
        let in_file = |ordinal: usize| ordinals.get(ordinal).copied().unwrap_or(ordinal);
        for repeat in repeats {
            let change = match repeat {
                Repeated::Name { first, again } => format!(
                    "Give credential {} a name of its own: credential {} has that name.",
                    in_file(again),
                    in_file(first)
                ),
                Repeated::Sha256 { first, again } => format!(
                    "List each credential once: credentials {} and {} have one SHA-256.",
                    in_file(first),
                    in_file(again)
                ),
            };
            refusals.push(refused(change));
        }
    });
    listed.ok().filter(|_| refusals.len() == before)
}

/// Returns credential `ordinal`, counted from 1, as `item` writes it, or none where any of its keys is refused, with each refusal in `refusals`.
fn credential(
    ordinal: usize,
    item: &toml::Value,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<ListedCredential> {
    let Some(table) = item.as_table() else {
        let change = format!(
            "Write credential {ordinal} as a table of `name`, `role`, `space` and `sha256`."
        );
        refusals.push(refused(change));
        return None;
    };
    for key in table.keys().filter(|key| !KEYS.contains(&key.as_str())) {
        let key = cli_runtime::cut(&as_written("", key));
        let change = format!(
            "Remove `{key}` from credential {ordinal}: a credential has the keys `name`, `role`, `space` and `sha256` alone."
        );
        refusals.push(refused(change));
    }
    let item = Item { ordinal, table };
    let name = item.key("name", name, &names(), refusals);
    let role = item.key("role", |role| Role::from_str(role).ok(), &roles(), refusals);
    let spaces = item.key("space", spaces, SPACE, refusals);
    let sha256 = item.key("sha256", sha256, SHA256, refusals);
    Some(ListedCredential {
        name: name?,
        role: role?,
        spaces: spaces?,
        sha256: sha256?,
    })
}

/// One credential's table, and where it is among them.
struct Item<'i> {
    /// Where it is, counted from 1.
    ordinal: usize,
    /// Its table.
    table: &'i toml::Table,
}

impl Item<'_> {
    /// Returns what `read` reads of the text of the key `key`, which takes what `takes` says, or none where it is missing or `read` reads nothing of it, with a refusal in `refusals`.
    fn key<T>(
        &self,
        key: &str,
        read: impl Fn(&str) -> Option<T>,
        takes: &str,
        refusals: &mut Vec<SettingRefusal>,
    ) -> Option<T> {
        let Self { ordinal, table } = self;
        let value = table.get(key);
        let read = value.and_then(toml::Value::as_str).and_then(read);
        if read.is_none() {
            let change = match value {
                None => format!("Give credential {ordinal} its `{key}`: {takes}."),
                Some(_) => format!("Write the `{key}` of credential {ordinal} as {takes}."),
            };
            refusals.push(refused(change));
        }
        read
    }
}

/// Returns `name` where it is written as a space's name is.
fn name(name: &str) -> Option<String> {
    Space::from_str(name).ok().map(|_| name.to_owned())
}

/// Returns the spaces that `space` names: one space, or every space for `*`.
fn spaces(space: &str) -> Option<Spaces> {
    if space == "*" {
        return Some(Spaces::Every);
    }
    Space::from_str(space).ok().map(Spaces::One)
}

/// Returns what a credential's `name` takes: a name written as a space's is, of at most [`Space::LONGEST`] characters.
fn names() -> String {
    format!(
        "a space's name is written: lower-case letters and digits, in groups joined by one `-` or `_`, of {} characters at most",
        Space::LONGEST
    )
}

/// Returns what a credential's `role` takes: one of the four roles, by their names.
fn roles() -> String {
    let names: Vec<String> = (Role::ALL.iter())
        .map(|role| format!("`{}`", role.name()))
        .collect();
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, before)) => format!("one of {} and {last}", before.join(", ")),
        None => String::new(),
    }
}

/// Returns the SHA-256 that `text` writes in 64 lower-case hexadecimal digits.
fn sha256(text: &str) -> Option<[u8; 32]> {
    let digits = |byte: &u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte);
    if text.len() != 64 || !text.as_bytes().iter().all(digits) {
        return None;
    }
    let nibble = |byte: u8| {
        char::from(byte)
            .to_digit(16)
            .and_then(|nibble| u8::try_from(nibble).ok())
    };
    let (pairs, _) = text.as_bytes().as_chunks::<2>();
    let bytes: Option<Vec<u8>> = (pairs.iter())
        .map(|&[high, low]| Some((nibble(high)? << 4) | nibble(low)?))
        .collect();
    bytes?.try_into().ok()
}

/// Returns the refusal of `access.credentials`, which the file alone writes, that needs `change`.
fn refused(change: String) -> SettingRefusal {
    SettingRefusal::new(CREDENTIALS.name, Layer::File, change)
}
