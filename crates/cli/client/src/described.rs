// SPDX-License-Identifier: Apache-2.0
//! What the description of a leaf that asks a server about a space holds of what it is told (command line §6, §7): the words with which each of its examples ends, its template's `--server` and `--space`, and those two in the schema of its `args`.

use output::PROGRAM;
use serde_json::{Map, Value, json};

/// The words with which each example of a leaf that asks a server about a space ends: the development server, which `--server` names, so that an example taken as it is written asks that server and no other, and the space `shop` (command line §6).
pub const ASKED: &str = concat!(" --server ", exchange::development!(), " --space shop");

/// Returns a leaf's template: the program's name, `path` and `words`, then `--server` and `--space`, which every leaf that asks a server about a space takes.
#[must_use]
pub fn template(path: &str, words: &str) -> String {
    format!("{PROGRAM} {path} {words} [--server <server>] [--space <space>]")
}

/// Returns the schema of a leaf's `args`: `properties`, then `server` and `space`, the space's form the one that `access::Space` states, with `required` among them, and no other member.
#[must_use]
pub fn parameters(properties: Value, required: &[&str]) -> Map<String, Value> {
    let mut properties = match properties {
        Value::Object(properties) => properties,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Map::new()
        }
    };
    properties.insert(
        "server".to_owned(),
        json!({"type": "string", "description": format!("The server's address: {}.", exchange::Address::FORM)}),
    );
    let space = schemars::schema_for!(access::Space);
    let form = |keyword: &str| space.get(keyword).cloned().unwrap_or_default();
    properties.insert(
        "space".to_owned(),
        json!({
            "type": "string",
            "pattern": form("pattern"),
            "maxLength": form("maxLength"),
            "description": format!("The space's name: {} (principals §1).", access::Space::FORM),
        }),
    );
    let schema = json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    });
    schema.as_object().cloned().unwrap_or_default()
}
