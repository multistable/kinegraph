// SPDX-License-Identifier: Apache-2.0
//! Generated files of the old format, each part with what a row of converting §3 or §6 says of it: what stands in the new file in its place, or that it goes, and what the result says of it. A file is put together of its parts, and so is what is to become of it, so that a part of which nothing is said is one that stands, or one that a row lets go without a word. Of a text of any form that opens as a read or a template does, a file expects only that the result names its place, which [`NAMED`] says: what each such text becomes is the written cases' to hold.
//!
//! The tests of a scenario's process and call, which stand beside the code, include this file by its path, so each file of its folder is named by its path too.
//!
//! [`Part`] is a part, [`Field`] one of an object with its two places, and [`Object`] an object as it is put together.

#[path = "generated/document.rs"]
pub(crate) mod document;
#[path = "generated/nodes.rs"]
pub(crate) mod nodes;
#[path = "generated/scenario.rs"]
pub(crate) mod scenario;
#[path = "generated/triggers.rs"]
pub(crate) mod triggers;
#[path = "generated/values.rs"]
pub(crate) mod values;

use proptest::prelude::{BoxedStrategy, Just, Strategy, prop_oneof};
use serde_json::{Map, Value, json};

/// What is said of a part of which a file expects only that the result names its place, in `changes` or in `left`, once or more; and what stands for that part in the new file that is expected.
pub(crate) const NAMED: &str = "named in `changes` or in `left`";

/// A part of an old file, with what the page says of it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Part {
    /// The part, as the old file holds it.
    pub(crate) old: Value,
    /// What stands in the new file in its place, or none where it goes.
    pub(crate) new: Option<Value>,
    /// What the result says of it and of what it holds, each thing once: the word of a change, or what it is that is left, and its place, as a pointer from this part.
    pub(crate) said: Vec<(&'static str, String)>,
}

impl Part {
    /// Returns the part `old`, in whose place `new` stands, with nothing said.
    pub(crate) fn becomes(old: Value, new: Value) -> Self {
        Self {
            old,
            new: Some(new),
            said: Vec::new(),
        }
    }

    /// Returns the part `old`, which stands as it stood, with nothing said.
    pub(crate) fn stands(old: Value) -> Self {
        Self::becomes(old.clone(), old)
    }

    /// Returns the part `old`, which goes without a word, as its row says that it does.
    pub(crate) fn goes(old: Value) -> Self {
        Self {
            old,
            new: None,
            said: Vec::new(),
        }
    }

    /// Returns the part `old`, which goes, and which the result says is dropped.
    pub(crate) fn dropped(old: Value) -> Self {
        Self::goes(old).said("dropped", "")
    }

    /// Returns the part `old`, of which it is expected only that the result names it.
    pub(crate) fn named(old: Value) -> Self {
        Self::becomes(old, json!(NAMED)).said(NAMED, "")
    }

    /// Returns this part with `word` said of what stands at `place` in it.
    pub(crate) fn said(mut self, word: &'static str, place: &str) -> Self {
        let said = (word, place.to_owned());
        if !self.said.contains(&said) {
            self.said.push(said);
        }
        self
    }

    /// Returns this part, in whose place stands what `new` makes of what stood there.
    pub(crate) fn within(mut self, new: impl FnOnce(Value) -> Value) -> Self {
        self.new = self.new.map(new);
        self
    }
}

/// Returns `new`, a new file, with [`NAMED`] in each place at which `expected` holds it.
pub(crate) fn marked(new: Value, expected: &Value) -> Value {
    match (new, expected) {
        (_, Value::String(text)) if text == NAMED => json!(NAMED),
        (Value::Array(items), Value::Array(expected)) if items.len() == expected.len() => {
            let items = items.into_iter().zip(expected);
            items
                .map(|(item, expected)| marked(item, expected))
                .collect()
        }
        (Value::Object(members), Value::Object(expected)) => {
            let members = members.into_iter().map(|(key, member)| {
                let expected = expected.get(&key).unwrap_or(&Value::Null);
                let member = marked(member, expected);
                (key, member)
            });
            Value::Object(members.collect())
        }
        (new, _) => new,
    }
}

/// Returns `said`, what the result says of an old file, in order, with [`NAMED`] once in place of all that it says of each place of which `expected` holds that word.
pub(crate) fn marked_said(
    said: Vec<(String, String)>,
    expected: &[(&'static str, String)],
) -> Vec<(String, String)> {
    let mut said: Vec<(String, String)> = said
        .into_iter()
        .map(|(word, place)| {
            let named = expected.contains(&(NAMED, place.clone()));
            (if named { NAMED.to_owned() } else { word }, place)
        })
        .collect();
    said.sort();
    said.dedup_by(|one, other| one == other && one.0 == NAMED);
    said
}

/// Returns the list of `items`, those that go left out of the new one.
pub(crate) fn list(items: Vec<Part>) -> Part {
    let (mut old, mut new, mut said) = (Vec::new(), Vec::new(), Vec::new());
    for (index, item) in items.into_iter().enumerate() {
        old.push(item.old);
        new.extend(item.new);
        let of_item = item.said.into_iter();
        said.extend(of_item.map(|(word, place)| (word, format!("/{index}{place}"))));
    }
    Part {
        old: Value::Array(old),
        new: Some(Value::Array(new)),
        said,
    }
}

/// A field of an old object: its place there, the place in the new object of what it becomes, each as names with `/` between them, and what it is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Field {
    /// Its place in the old object.
    pub(crate) from: String,
    /// Its place in the new one.
    pub(crate) to: String,
    /// What it is, and what becomes of it.
    pub(crate) part: Part,
}

/// Returns a field at `from`, which becomes what stands at `to`, that is stated as anything but `null`, or left out: of one of `forms`.
pub(crate) fn required(
    from: &str,
    to: &str,
    forms: impl Strategy<Value = Part> + 'static,
) -> BoxedStrategy<Vec<Field>> {
    let (from, to) = (from.to_owned(), to.to_owned());
    let stated = forms.prop_map(move |part| {
        vec![Field {
            from: from.clone(),
            to: to.clone(),
            part,
        }]
    });
    prop_oneof![1 => Just(Vec::new()), 4 => stated].boxed()
}

/// Returns a field at `from`, which becomes what stands at `to`, that the old format required a value of: left out, stated as `null`, which is no field left out and is left as a value, or of one of `forms`.
pub(crate) fn must(
    from: &str,
    to: &str,
    forms: impl Strategy<Value = Part> + 'static,
) -> BoxedStrategy<Vec<Field>> {
    let null = Just(Part::stands(Value::Null).said("value", ""));
    required(from, to, prop_oneof![1 => null, 8 => forms])
}

/// Returns a field at `from`, which becomes what stands at `to`, that the old format did not require: left out, stated as `null`, which goes without a word, or of one of `forms`.
pub(crate) fn optional(
    from: &str,
    to: &str,
    forms: impl Strategy<Value = Part> + 'static,
) -> BoxedStrategy<Vec<Field>> {
    let null = Just(Part::goes(Value::Null));
    required(from, to, prop_oneof![1 => null, 4 => forms])
}

/// Returns a field that no row names, or none: one under `from`, which stands under its old name under `to` and is left.
pub(crate) fn unnamed(from: &str, to: &str) -> BoxedStrategy<Vec<Field>> {
    let (from, to) = (format!("{from}unnamed"), format!("{to}unnamed"));
    required(&from, &to, left())
}

/// Returns values of any form, `null` among them, of a field that no row names, each of which stands and is left.
pub(crate) fn left() -> impl Strategy<Value = Part> {
    json_strategies::values().prop_map(|value| Part::stands(value).said("field", ""))
}

/// An object as it is put together, and what becomes of it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Object {
    /// The old object.
    old: Map<String, Value>,
    /// The new one.
    new: Map<String, Value>,
    /// What is said of its fields.
    said: Vec<(&'static str, String)>,
}

impl Object {
    /// Returns an object of `fields`.
    pub(crate) fn of(fields: Vec<Field>) -> Self {
        let mut object = Self::default();
        for field in fields {
            object.add(field);
        }
        object
    }

    /// Adds `field` to the old object, and what it becomes to the new one.
    pub(crate) fn add(&mut self, field: Field) {
        let Field { from, to, part } = field;
        put(&mut self.old, &from, part.old);
        if let Some(new) = part.new {
            put(&mut self.new, &to, new);
        }
        self.say(&format!("/{from}"), part.said);
    }

    /// Says each of `said` of what stands at `place` in the object.
    pub(crate) fn say(&mut self, place: &str, said: Vec<(&'static str, String)>) {
        let said = said.into_iter();
        (self.said).extend(said.map(|(word, within)| (word, format!("{place}{within}"))));
    }

    /// Writes `value` at `place` in the new object, where nothing stands: what converting writes out.
    pub(crate) fn fill(&mut self, place: &str, value: Value) {
        if !self.has(place) {
            put(&mut self.new, place, value);
        }
    }

    /// Returns whether anything stands at `place` in the new object.
    pub(crate) fn has(&self, place: &str) -> bool {
        let new = Value::Object(self.new.clone());
        new.pointer(&format!("/{place}")).is_some()
    }

    /// Returns the object as a part.
    pub(crate) fn part(self) -> Part {
        Part {
            old: Value::Object(self.old),
            new: Some(Value::Object(self.new)),
            said: self.said,
        }
    }
}

/// Puts `value` in `object` at `place`, names with `/` between them, each but the last an object, made where it is missing.
fn put(object: &mut Map<String, Value>, place: &str, value: Value) {
    if let Some((first, rest)) = place.split_once('/') {
        let inside = object.entry(first).or_insert_with(|| json!({}));
        put(inside.as_object_mut().unwrap(), rest, value);
    } else {
        let before = object.insert(place.to_owned(), value);
        assert_eq!(before, None, "two values stand at {place}");
    }
}
