// SPDX-License-Identifier: Apache-2.0
//! Each `x-takes` of a kind's `config` that this build does not read (manifest §2, §7, 4): one at a
//! position that the walk of `takes.rs` does not come to, or comes to and reads none of, beside a
//! `$ref` in Draft 7. The check of the manifest refuses each once, where it stands, as what this
//! build does not read. So a kind's author learns of it there, and not from a node that is refused
//! or from a text that a run hands on with its braces. Each finding ends with a way that the check
//! takes: of an expression, which covers any position, the field that holds this one may say it; of a
//! template or a secret, whose position text fits, the position says it beside a `type` of its own.
//!
//! An `x-takes` is looked for in each object of `config`, under a keyword that no draft names and
//! in a definition that no `$ref` gives too. A property that is itself named `x-takes` is none, and
//! no value of `const`, `enum`, `default` or `examples` holds one.

use std::collections::BTreeMap;

use pointer::Pointer;
use serde_json::{Map, Value};

use super::{MEMBERS, Position, REFERRED, Word, listing, other};
use crate::lock::schemas::{BY_KEY, UNREAD};

/// The keywords in whose value no `x-takes` is a position's: four hold values that a node may
/// write, and the keys of the fifth are the names of properties.
const NO_POSITION: [&str; 5] = ["const", "enum", "default", "examples", "dependentRequired"];

/// Returns the finding of each `x-takes` in `config`, a kind's, that this build does not read, by
/// where the schema that holds it stands in `config`.
pub(crate) fn unread(config: &Value) -> BTreeMap<Pointer, String> {
    let mut reached = BTreeMap::new();
    let mut next = vec![Position::root(config)];
    while let Some(position) = next.pop() {
        next.extend(position.held());
        reached.insert(position.at.clone(), position);
    }
    let mut unread = BTreeMap::new();
    marked(config, &Pointer::root(), &mut |at, says| {
        if let Some(finding) = passed_by(&reached, at, says) {
            unread.insert(at.clone(), finding);
        }
    });
    unread
}

impl Position<'_> {
    /// Returns each position inside this one that [`Position::member`] and [`Position::item`] give
    /// a schema, once.
    fn held(&self) -> Vec<Self> {
        let Some(schema) = self.read() else {
            return Vec::new();
        };
        let declared = schema.get("properties").and_then(Value::as_object);
        let declared = declared.into_iter().flat_map(Map::keys);
        let declared = declared.map(|key| self.member(key));
        let others = other(schema).map(|other| self.inside(schema, Some(other), &MEMBERS));
        // The item past the last that a list gives a schema has that of every item past it.
        let (listed, _) = listing(self.draft, schema);
        let items = 0..=listed.map_or(0, |(listed, _)| listed.len());
        let items = items.map(|index| self.item(index));
        let held = declared.chain(others).chain(items);
        held.filter(|position| position.schema.is_some()).collect()
    }
}

/// Calls `visit` with the place of each object that holds an `x-takes` of a position, and with what
/// that says: `value`, which stands at `at` in a `config`, and then each inside it.
fn marked(value: &Value, at: &Pointer, visit: &mut impl FnMut(&Pointer, &Value)) {
    match value {
        Value::Object(schema) => {
            if let Some(says) = schema.get("x-takes") {
                visit(at, says);
            }
            for (keyword, value) in schema {
                let at = at.key(keyword);
                if NO_POSITION.contains(&keyword.as_str()) {
                    continue;
                }
                match value
                    .as_object()
                    .filter(|_| BY_KEY.contains(&keyword.as_str()))
                {
                    Some(schemas) => {
                        for (key, schema) in schemas {
                            marked(schema, &at.key(key), visit);
                        }
                    }
                    None => marked(value, &at, visit),
                }
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                marked(item, &at.index(index), visit);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Returns what the position of a template or of a secret is to have, as a finding asks for it: its
/// type is read by its `type` alone, and beside none of the keywords that the check does not read
/// there.
fn typed() -> String {
    let [first, second, third, last] = UNREAD.map(|keyword| Value::from(keyword).to_string());
    format!(
        "a \"type\" of its own that text fits, as [\"string\", \"null\"], and none of {first}, \
         {second}, {third} and {last} beside it"
    )
}

/// Returns the finding of an `x-takes` of the schema at `at`, which says `says`, in a `config` whose
/// walk comes to the positions `reached`, each by where its schema stands; none where it is read
/// there, and none inside a list where a schema is to stand, which the draft's own schema refuses in
/// its place.
fn passed_by(
    reached: &BTreeMap<Pointer, Position<'_>>,
    at: &Pointer,
    says: &Value,
) -> Option<String> {
    let mut here = Pointer::root();
    let mut last = reached.get(&here)?;
    let mut past = None;
    for step in at.steps() {
        here = here.key(&step);
        if let Some(position) = reached.get(&here) {
            last = position;
            past = None;
        } else if past.is_none() {
            past = Some(step);
        }
    }
    let text = match says.as_str().and_then(Word::written) {
        Some(Word::Template | Word::Secret) => true,
        Some(Word::Expression) | None => false,
    };
    if last.read().is_none() {
        let mend = if text {
            let typed = typed();
            format!(
                "write the schema without the \"$ref\", give this position {typed}, and say it there."
            )
        } else {
            "write the schema without the \"$ref\", and say there what the position takes."
                .to_owned()
        };
        let referring = last.schema.is_some_and(Value::is_object);
        return referring.then(|| {
            format!(
                "This build does not read an \"x-takes\" beside {REFERRED}, which reads no \
                 keyword there: {mend}"
            )
        });
    }
    let past = past?;
    let loose = past == "additionalProperties";
    let beside = if loose {
        " beside \"patternProperties\""
    } else {
        ""
    };
    let declared = "declare this position itself by \"properties\", \"additionalProperties\" or \
                    \"items\" from the root of \"config\"";
    let mend = match (text, loose) {
        (true, true) => format!(
            "declare the member by its name in \"properties\", or write the object without \
             \"patternProperties\", give this position {}, and say it there.",
            typed()
        ),
        (true, false) => format!("{declared}, with {}, and say it there.", typed()),
        (false, true | false) => format!(
            "say it at the field of \"config\" that holds this position, where it covers each one \
             inside, or {declared}, and say it there."
        ),
    };
    Some(format!(
        "This build does not read an \"x-takes\" beneath {}{beside}: {mend}",
        Value::from(past)
    ))
}
