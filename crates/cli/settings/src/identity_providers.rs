// SPDX-License-Identifier: Apache-2.0
//! The identity providers, as the file writes them (settings §3), and what a start refuses of them (principals §6.2 to §6.5).
//!
//! The keys that a server reads of one are those of a credential that it signed (principals §2.1). `people`, `client_secret_file` and `scopes`, of the one for people, are not read, and are refused where the file writes them, as a key that no identity provider has is: a server that passed them over would be taken for one that gives people a session.

use std::str::FromStr as _;

use access::Role;
use exchange::Place;
use principals::{
    ClaimValue, Gives, IdentityProvider, IdentityProviders, NoPrefix, Prefix, Required, RoleGiven,
    Shared, SpaceGiven,
};
use serde_json::Number;
use toml::Value;

use crate::SettingRefusal;
use crate::credentials::{roles, spaces};
use crate::file::as_written;
use crate::item::{Item, refused};
use crate::table::IDENTITY_PROVIDERS;
use crate::takes::Takes as _;

/// The keys of an identity provider's table that are read, each once.
const KEYS: [&str; 8] = [
    "issuer", "keys", "audience", "prefix", "name", "required", "space", "role",
];

/// The same keys, as a refusal says them.
const WRITTEN: &str =
    "`issuer`, `keys`, `audience`, `prefix`, `name`, `required`, `space` and `role`";

/// What an identity provider's `keys` takes.
const PLACE: &str = "an `https://` address, or an `http://` one at `127.0.0.1`, `[::1]` or `localhost`, with no user and no fragment, and with each character that an address does not hold written as `%` and its two hexadecimal digits";

/// What an identity provider's `prefix` takes.
const PREFIX: &str =
    "a lower-case letter, and then lower-case letters, digits and `-`, 32 characters at most";

/// What a claim's name takes.
const CLAIM: &str = "a claim's name, of one character or more";

/// What the value of a claim takes.
const VALUE: &str = "a text, a number, or `true` or `false`";

/// What an identity provider's `space` takes.
const SPACE: &str = "a space's name, `\"*\"` for every space, or a table of the one key `claim`, the name of the claim that holds the space";

/// The identity providers that the file names, and where the keys of each are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Named {
    /// What a server trusts of each, in the file's order.
    pub(crate) providers: IdentityProviders,
    /// Where the keys of each are, by its prefix, in the same order.
    pub(crate) keys: Vec<(Prefix, Place)>,
}

/// Returns the identity providers that `value` names, in its order, or none where any of them is refused, with each refusal in `refusals`: that there are too many, then those of each one's keys, then those of two that may not stand together (principals §6.4), which [`IdentityProviders`] finds.
pub(crate) fn read(value: &Value, refusals: &mut Vec<SettingRefusal>) -> Option<Named> {
    let before = refusals.len();
    let Some(items) = value.as_array() else {
        let change = "Write `access.identity_providers` as a list of tables, each under `[[access.identity_providers]]`.";
        refusals.push(refused(&IDENTITY_PROVIDERS, change.to_owned()));
        return None;
    };
    if items.len() > IdentityProviders::MOST {
        let change = format!(
            "Name {} identity providers at most.",
            IdentityProviders::MOST
        );
        refusals.push(refused(&IDENTITY_PROVIDERS, change));
    }
    let read: Vec<(usize, (IdentityProvider, Place))> = (1..)
        .zip(items)
        .filter_map(|(ordinal, item)| Some((ordinal, provider(ordinal, item, refusals)?)))
        .collect();
    let (ordinals, read): (Vec<usize>, Vec<(IdentityProvider, Place)>) = read.into_iter().unzip();
    let (providers, places): (Vec<IdentityProvider>, Vec<Place>) = read.into_iter().unzip();
    let keys = (providers.iter().map(|provider| provider.prefix.clone()))
        .zip(places)
        .collect();
    let providers = IdentityProviders::new(providers).map_err(|shared| {
        let in_file = |ordinal: usize| ordinals.get(ordinal).copied().unwrap_or(ordinal);
        for shared in shared {
            let (key, first, again) = match shared {
                Shared::Issuer { first, again } => ("an `issuer`", first, again),
                Shared::Prefix { first, again } => ("a `prefix`", first, again),
            };
            let change = format!(
                "Give identity provider {} {key} of its own: identity provider {} has that one.",
                in_file(again),
                in_file(first)
            );
            refusals.push(refused(&IDENTITY_PROVIDERS, change));
        }
    });
    let providers = providers.ok().filter(|_| refusals.len() == before)?;
    Some(Named { providers, keys })
}

/// Returns identity provider `ordinal`, counted from 1, as `item` writes it, and where its keys are, or none where any of its keys is refused, with each refusal in `refusals`.
fn provider(
    ordinal: usize,
    item: &Value,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<(IdentityProvider, Place)> {
    let Some(table) = item.as_table() else {
        let change = format!("Write identity provider {ordinal} as a table of {WRITTEN}.");
        refusals.push(refused(&IDENTITY_PROVIDERS, change));
        return None;
    };
    for key in table.keys().filter(|key| !KEYS.contains(&key.as_str())) {
        let key = cli_runtime::cut(&as_written("", key));
        let change = format!(
            "Remove `{key}` from identity provider {ordinal}: this server reads the keys {WRITTEN} of an identity provider alone."
        );
        refusals.push(refused(&IDENTITY_PROVIDERS, change));
    }
    let item = Item {
        setting: &IDENTITY_PROVIDERS,
        what: "identity provider",
        ordinal,
        table,
    };
    let issuer = item.text("issuer", String::text, String::TAKES, refusals);
    let place = item.text("keys", Place::parse, PLACE, refusals);
    let audience = item.text("audience", String::text, String::TAKES, refusals);
    let prefix = prefix(&item, refusals);
    let name = if table.contains_key("name") {
        item.text("name", String::text, CLAIM, refusals)
    } else {
        Some(IdentityProvider::NAME.to_owned())
    };
    let required = required(&item, refusals);
    let space = item.key("space", space, SPACE, refusals);
    let role = role(&item, refusals);
    let provider = IdentityProvider {
        issuer: issuer?,
        audience: audience?,
        prefix: prefix?,
        name: name?,
        required: required?,
        space: space?,
        role: role?,
    };
    Some((provider, place?))
}

/// Returns the prefix of `item`, or none where it is refused: as one that is not written as a prefix is, or as one that names principals of no identity provider.
fn prefix(item: &Item<'_>, refusals: &mut Vec<SettingRefusal>) -> Option<Prefix> {
    let written = item.table.get("prefix").and_then(Value::as_str);
    if written.map(Prefix::from_str) == Some(Err(NoPrefix::Taken)) {
        let change = format!(
            "Give identity provider {} another `prefix`: `listed` and `dev` begin the names of principals that no identity provider has.",
            item.ordinal
        );
        refusals.push(refused(item.setting, change));
        return None;
    }
    item.text("prefix", |prefix| prefix.parse().ok(), PREFIX, refusals)
}

/// Returns the claims that `item` requires, none where it names none, or nothing where any of them is refused, each by its name.
fn required(item: &Item<'_>, refusals: &mut Vec<SettingRefusal>) -> Option<Vec<Required>> {
    if !item.table.contains_key("required") {
        return Some(Vec::new());
    }
    let takes = "a table from a claim's name to the value that the claim must have";
    let table = item.key(
        "required",
        |value| value.as_table().cloned(),
        takes,
        refusals,
    )?;
    let before = refusals.len();
    let required = table.iter().filter_map(|(claim, value)| {
        let value = claim_value(value);
        if value.is_none() {
            let change = format!(
                "Write the value of `{}` in the `required` of identity provider {} as {VALUE}.",
                cli_runtime::cut(&as_written("", claim)),
                item.ordinal
            );
            refusals.push(refused(item.setting, change));
        }
        let claim = claim.clone();
        value.map(|value| Required { claim, value })
    });
    let required = required.collect();
    (refusals.len() == before).then_some(required)
}

/// Returns the space that `value` gives: one space, every space, or a claim's.
fn space(value: &Value) -> Option<SpaceGiven> {
    if let Some(table) = value.as_table() {
        return (table.len() == 1)
            .then(|| claim(table).map(SpaceGiven::Claim))
            .flatten();
    }
    value.as_str().and_then(spaces).map(SpaceGiven::Same)
}

/// Returns the role that `item` gives: one of the four, or by a claim, or none where it is refused, each item of `gives` by its place.
fn role(item: &Item<'_>, refusals: &mut Vec<SettingRefusal>) -> Option<RoleGiven> {
    let takes = format!(
        "{}, or a table of `claim`, a claim's name, and `gives`, a list of tables that each hold a `value` and a `role`",
        roles()
    );
    let (claim, gives) = match item.key("role", RoleWritten::read, &takes, refusals)? {
        RoleWritten::Same(role) => return Some(RoleGiven::Same(role)),
        RoleWritten::Claim { claim, gives } => (claim, gives),
    };
    let before = refusals.len();
    let gives = (1..).zip(&gives).filter_map(|(place, value)| {
        let read = given(value);
        if read.is_none() {
            let change = format!(
                "Write item {place} of the `gives` of identity provider {} as a table of `value`, {VALUE}, and `role`, {}.",
                item.ordinal,
                roles()
            );
            refusals.push(refused(item.setting, change));
        }
        read
    });
    let gives = gives.collect();
    (refusals.len() == before).then_some(RoleGiven::Claim { claim, gives })
}

/// A `role` as the file writes it, before the items of its `gives` are read.
enum RoleWritten {
    /// One role.
    Same(Role),
    /// A claim, and what its values give.
    Claim {
        /// The claim's name.
        claim: String,
        /// The items of `gives`.
        gives: Vec<Value>,
    },
}

impl RoleWritten {
    /// Returns the role that `value` writes, or none where it writes none of the two forms.
    fn read(value: &Value) -> Option<Self> {
        if let Some(table) = value.as_table() {
            let gives = table.get("gives")?.as_array()?.clone();
            let claim = claim(table)?;
            return (table.len() == 2).then_some(Self::Claim { claim, gives });
        }
        Role::from_str(value.as_str()?).ok().map(Self::Same)
    }
}

/// Returns the name of the claim that `table` holds at `claim`.
fn claim(table: &toml::Table) -> Option<String> {
    table.get("claim")?.as_str().and_then(String::text)
}

/// Returns the role that an item of `gives` gives, and for which value: a table of the two alone.
fn given(item: &Value) -> Option<Gives> {
    let table = item.as_table().filter(|table| table.len() == 2)?;
    Some(Gives {
        value: claim_value(table.get("value")?)?,
        role: Role::from_str(table.get("role")?.as_str()?).ok()?,
    })
}

/// Returns what `value` writes of a claim: a text, a number that JSON writes, or a boolean.
fn claim_value(value: &Value) -> Option<ClaimValue> {
    match value {
        Value::String(text) => Some(ClaimValue::Text(text.clone())),
        Value::Integer(whole) => Some(ClaimValue::Number(Number::from(*whole))),
        Value::Float(number) => Number::from_f64(*number).map(ClaimValue::Number),
        Value::Boolean(boolean) => Some(ClaimValue::Boolean(*boolean)),
        Value::Datetime(_) | Value::Array(_) | Value::Table(_) => None,
    }
}
