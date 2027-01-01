// SPDX-License-Identifier: Apache-2.0
//! The schema of the file that `--config` names, written from the one table of settings: each setting under its name, with what it takes. It is the file `contracts/schemas/settings.v1.json`, which the generator of the published language writes beside its own, and to which the chart's check holds the chart's values.
//!
//! Each form is stated where it is used, with no `$defs`, so that whoever takes a part of the schema, as the chart does, takes it whole. And no keyword is one that draft 7 reads otherwise, since Helm reads the chart's schema as that draft.

use std::borrow::Cow;

use output::Generated;
use serde_json::{Map, Value, json};

use crate::item::{Key, Needed};
use crate::table::{SETTINGS, Setting};
use crate::takes::Takes;

/// What the schema says of itself.
const FILE: &str = "The settings of a server that this program reads, each with what it takes, as the file that `--config` names writes them in TOML (settings §2, §3). A start refuses what this schema refuses. It may refuse what this schema takes too, since a schema does not say all that a start asks: that a setting goes with another or rules it out; that no two items of a list share what each has alone; that a file is there and can be read; the whole form of an address, and its port; that a name of the database's is counted in bytes, and that a schema's holds no U+0000; that an identity provider's `keys` are not over `http://` on another machine, and that its `prefix` is neither `listed` nor `dev`, which are the program's own; and that an integer is written with no fraction, since JSON Schema calls `8.0` one too. The program says each of these as it starts, and no server runs (settings §4).";

/// What a setting, or a key of a table that a list holds, takes: in words, and as a schema says it.
pub(crate) struct Taken {
    /// The words, as they follow "It takes".
    pub(crate) words: Cow<'static, str>,
    /// The keywords of JSON Schema that hold it.
    pub(crate) keywords: Value,
}

/// Returns what a value that is read into `T` takes.
pub(crate) fn taken<T: Takes>() -> Taken {
    Taken {
        words: T::TAKES.into(),
        keywords: T::schema(),
    }
}

/// Returns the file that states the schema of a server's settings, as the table of settings stands.
///
/// # Examples
///
/// ```
/// let file = kinegraph_settings::generated();
/// assert_eq!(file.path, "contracts/schemas/settings.v1.json");
/// assert!(file.text.contains("\"api_key_file\""));
/// ```
#[must_use]
pub fn generated() -> Generated {
    let settings: Vec<(&str, &Setting)> = (SETTINGS.iter())
        .map(|setting| (setting.name, *setting))
        .collect();
    let mut schema = Map::new();
    let draft = "https://json-schema.org/draft/2020-12/schema";
    schema.insert("$schema".to_owned(), draft.into());
    schema.insert("title".to_owned(), "Settings".into());
    schema.insert("description".to_owned(), FILE.into());
    schema.extend(tables(&settings));
    Generated {
        path: "contracts/schemas/settings.v1.json",
        text: format!("{:#}\n", Value::Object(schema)),
    }
}

/// Returns the keywords that hold a table of `settings`, each by what is left of its name within the table: a setting by its key, and those that share a first key as the table of that key, in the order of settings §2.
fn tables(settings: &[(&str, &Setting)]) -> Map<String, Value> {
    let mut properties = Map::new();
    for (name, setting) in settings {
        let Some((key, _)) = name.split_once('.') else {
            properties.insert((*name).to_owned(), said(setting.says, (setting.takes)()));
            continue;
        };
        let within: Vec<(&str, &Setting)> = (settings.iter())
            .filter_map(|(name, setting)| {
                let rest = name.strip_prefix(key)?.strip_prefix('.')?;
                Some((rest, *setting))
            })
            .collect();
        properties.insert(key.to_owned(), Value::Object(tables(&within)));
    }
    table(properties, &[])
}

/// Returns the keywords that hold a table of a list, whose keys are `keys` and no other.
pub(crate) fn item(keys: &[Key]) -> Value {
    let properties = (keys.iter())
        .map(|key| (key.name.to_owned(), said(key.says, (key.takes)())))
        .collect();
    let always: Vec<&str> = (keys.iter())
        .filter(|key| key.needed == Needed::Always)
        .map(|key| key.name)
        .collect();
    Value::Object(table(properties, &always))
}

/// Returns the keywords that hold a table of the keys `properties` and no other, of which each table has those of `always`.
fn table(properties: Map<String, Value>, always: &[&str]) -> Map<String, Value> {
    let mut table = Map::new();
    table.insert("type".to_owned(), "object".into());
    table.insert("additionalProperties".to_owned(), false.into());
    if !always.is_empty() {
        table.insert("required".to_owned(), json!(always));
    }
    table.insert("properties".to_owned(), Value::Object(properties));
    table
}

/// Returns what a schema states of a setting or of a key that `says` what it says and takes `taken`: a description of both, and the keywords.
fn said(says: &str, taken: Taken) -> Value {
    let Taken { words, keywords } = taken;
    let mut said = Map::new();
    said.insert(
        "description".to_owned(),
        format!("{says} It takes {words}.").into(),
    );
    if let Value::Object(keywords) = keywords {
        said.extend(keywords);
    }
    Value::Object(said)
}
