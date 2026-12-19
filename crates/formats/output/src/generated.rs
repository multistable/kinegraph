// SPDX-License-Identifier: Apache-2.0
//! The committed files that are written from the types of the published language.
//!
//! Other languages read these files and never the Rust source, so a committed file that differs from its type would tell them something false. Writing and checking share one answer, [`Generated::stale`]: the example `schemas` writes the files, and CI and the tests ask whether one is stale.

use graphs::{Document, LockFile, Manifest};
use schemars::transform::RecursiveTransform;
use schemars::{JsonSchema, Schema, generate::SchemaSettings};
use serde_json::{Map, Value, json};

use crate::Description;

/// A file that is written from a type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generated {
    /// Where the file stands, from the repository's root.
    pub path: &'static str,
    /// What it holds, as the type stands now.
    pub text: String,
}

impl Generated {
    /// Returns whether the `committed` text, or none where the file does not exist, is not what the type says now.
    #[must_use]
    pub fn stale(&self, committed: Option<&str>) -> bool {
        committed != Some(self.text.as_str())
    }
}

/// Returns every file that is written from the types of the published language: this crate's, and those of each context's crate in `crates/formats`.
#[must_use]
pub fn generated() -> Vec<Generated> {
    vec![
        Generated {
            path: "contracts/schemas/describe.v1.json",
            text: schema::<Description>(),
        },
        Generated {
            path: "contracts/schemas/document.v1.json",
            text: schema::<Document>(),
        },
        Generated {
            path: "contracts/schemas/manifest.v1.json",
            text: schema::<Manifest>(),
        },
        Generated {
            path: "contracts/schemas/lock.v1.json",
            text: schema::<LockFile>(),
        },
    ]
}

/// Returns the JSON Schema of `T`, of the 2020-12 draft, as a file holds it.
fn schema<T: JsonSchema>() -> String {
    let schema = SchemaSettings::draft2020_12()
        .with_transform(RecursiveTransform(tighten))
        .into_generator()
        .into_root_schema_for::<T>();
    format!("{:#}\n", schema.to_value())
}

/// Removes from one schema what no published format means.
///
/// The `null` that schemars adds to a field that may be left out goes: the pages give such a field no `null`, and the check refuses a value of a form that its page does not give (document §7 and manifest §7, item 1). A field that takes any JSON value, such as a message edge's `payload` or a document's `output`, keeps `null` as one of its values. And `format` goes, since the engine never asserts it (types §2.1), and a reader in another language would take it for a promise.
fn tighten(schema: &mut Schema) {
    let Some(object) = schema.as_object_mut() else {
        return;
    };
    object.remove("format");
    let required: Vec<String> = object
        .get("required")
        .and_then(Value::as_array)
        .map_or_default(|names| {
            names
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        });
    if let Some(Value::Object(properties)) = object.get_mut("properties") {
        for (name, property) in properties.iter_mut() {
            if !required.contains(name)
                && let Value::Object(property) = property
            {
                drop_null(property);
            }
        }
    }
}

/// Takes `null` out of the schema of a field that may be left out, in the two forms in which a schema says "or null".
fn drop_null(property: &mut Map<String, Value>) {
    if let Some(Value::Array(types)) = property.get_mut("type") {
        types.retain(|name| name != "null");
        if let [only] = types.as_slice() {
            let only = only.clone();
            property.insert("type".to_owned(), only);
        }
    }
    let null = json!({"type": "null"});
    let Some(Value::Array(any_of)) = property.get("anyOf") else {
        return;
    };
    let kept: Vec<Value> = any_of.iter().filter(|one| **one != null).cloned().collect();
    if let [Value::Object(only)] = kept.as_slice() {
        let only = only.clone();
        property.remove("anyOf");
        for (keyword, value) in only {
            property.entry(keyword).or_insert(value);
        }
    } else {
        property.insert("anyOf".to_owned(), Value::Array(kept));
    }
}
