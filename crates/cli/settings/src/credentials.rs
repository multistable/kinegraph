// SPDX-License-Identifier: Apache-2.0
//! The listed credentials, as the file writes them (settings §3), and what a start refuses of them (principals §6).

use std::str::FromStr as _;

use access::{Role, Space};
use principals::{Listed, ListedCredential, Repeated, Spaces};
use schemars::{JsonSchema as _, SchemaGenerator};
use serde_json::{Value, json};

use crate::SettingRefusal;
use crate::file::as_written;
use crate::item::{Item, Key, Needed, refused};
use crate::table::CREDENTIALS;
use crate::takes::schema::{Taken, item};

/// The keys of a credential's table, each once.
const KEYS: [Key; 4] = [
    Key {
        name: "name",
        needed: Needed::Always,
        says: "Its name. Its principal is `listed:<name>`.",
        takes: || Taken {
            words: format!("a text written as {}", names()).into(),
            keywords: space_named(),
        },
    },
    Key {
        name: "role",
        needed: Needed::Always,
        says: "The role that it gives.",
        takes: role_taken,
    },
    Key {
        name: "space",
        needed: Needed::Always,
        says: "The space that it is for.",
        takes: || Taken {
            words: SPACE.into(),
            keywords: spaces_named(),
        },
    },
    Key {
        name: "sha256",
        needed: Needed::Always,
        says: "What the credential is known by. It is no secret.",
        takes: || Taken {
            words: SHA256.into(),
            keywords: json!({"type": "string", "pattern": "^[0-9a-f]{64}$"}),
        },
    },
];

/// What a credential's `space` takes.
const SPACE: &str = "a space's name, or `\"*\"` for every space";

/// What a credential's `sha256` takes.
const SHA256: &str =
    "the SHA-256 of the credential as it is presented, in 64 lower-case hexadecimal digits";

/// Returns what `access.credentials` takes.
pub(crate) fn taken() -> Taken {
    Taken {
        words: "a list of tables, each of the keys `name`, `role`, `space` and `sha256`".into(),
        keywords: json!({"type": "array", "items": item(&KEYS)}),
    }
}

/// Returns what a `role` takes.
pub(crate) fn role_taken() -> Taken {
    Taken {
        words: roles().into(),
        keywords: json!({"enum": Role::ALL.map(Role::name)}),
    }
}

/// Returns the keywords that hold a text that is written as a space's name is: those of the published type.
fn space_named() -> Value {
    let space = Space::json_schema(&mut SchemaGenerator::default());
    json!({"type": "string", "pattern": space.get("pattern"), "maxLength": space.get("maxLength")})
}

/// Returns the keywords that hold what a `space` takes as a text: a space's name, or `*`.
pub(crate) fn spaces_named() -> Value {
    let mut named = space_named();
    if let Some(Value::String(pattern)) = named.get_mut("pattern") {
        let name = pattern.trim_start_matches('^').trim_end_matches('$');
        *pattern = format!(r"^({name}|\*)$");
    }
    named
}

/// Returns the credentials that `value` lists, in its order, or none where any of them is refused, with each refusal in `refusals`: those of each credential's keys, then those of two that may not stand together (principals §6.4), which [`Listed`] finds.
pub(crate) fn read(value: &toml::Value, refusals: &mut Vec<SettingRefusal>) -> Option<Listed> {
    let before = refusals.len();
    let Some(items) = value.as_array() else {
        let change =
            "Write `access.credentials` as a list of tables, each under `[[access.credentials]]`.";
        refusals.push(refused(&CREDENTIALS, change.to_owned()));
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
            refusals.push(refused(&CREDENTIALS, change));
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
        refusals.push(refused(&CREDENTIALS, change));
        return None;
    };
    for key in (table.keys()).filter(|key| !KEYS.iter().any(|known| known.name == *key)) {
        let key = cli_runtime::cut(&as_written("", key));
        let change = format!(
            "Remove `{key}` from credential {ordinal}: a credential has the keys `name`, `role`, `space` and `sha256` alone."
        );
        refusals.push(refused(&CREDENTIALS, change));
    }
    let item = Item {
        setting: &CREDENTIALS,
        what: "credential",
        ordinal,
        table,
    };
    let name = item.text("name", name, &names(), refusals);
    let role = item.text("role", |role| Role::from_str(role).ok(), &roles(), refusals);
    let spaces = item.text("space", spaces, SPACE, refusals);
    let sha256 = item.text("sha256", sha256, SHA256, refusals);
    Some(ListedCredential {
        name: name?,
        role: role?,
        spaces: spaces?,
        sha256: sha256?,
    })
}

/// Returns `name` where it is written as a space's name is.
fn name(name: &str) -> Option<String> {
    Space::from_str(name).ok().map(|_| name.to_owned())
}

/// Returns the spaces that `space` names: one space, or every space for `*`.
pub(crate) fn spaces(space: &str) -> Option<Spaces> {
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

/// Returns what a `role` takes: one of the four roles, by their names.
pub(crate) fn roles() -> String {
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
