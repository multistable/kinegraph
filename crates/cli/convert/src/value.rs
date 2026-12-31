// SPDX-License-Identifier: Apache-2.0
//! A value of the old format where that format could read one: in a kind's own field at any depth, in a message edge's payload, in a trigger's mapping and in the document's output (converting §3, the rows on a value).
//!
//! An object of the one key `$path`, or a text that is nothing but a path, becomes the expression that reads the path; an object of the one key `$expr` stands, since converting reads no `JSONata`; and a template becomes what its field takes, which [`Takes`] says. An object that holds `$path` or `$expr` in any other form, a text that opens with `$.` and is neither a path nor a template, and a text with a `{{` that opens no slot, are left as they stood. Every other value is the value that it was, and so is every key.

use output::{ChangeWord, LeftWhat};

use crate::new::{New, Origin};
use crate::old::{Json, Old};
use crate::path::path;
use crate::said::Said;
use crate::template::{Slots, slots};

/// The key of an object that is an expression, in both formats.
const EXPRESSION: &str = "$expr";

/// What the old format took a text that opens with it for: a path.
const READ: &str = "$.";

/// What the field that a value stands in takes, as far as converting knows, by which a template in it is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Takes {
    /// An expression and no template.
    Expression,
    /// A template.
    Template,
    /// A literal alone, or what this page does not say.
    Other,
}

/// Returns the value that `old`, in a field that takes `takes`, becomes, and says what goes with it.
pub(crate) fn value(old: &Old, takes: Takes, said: &mut Said) -> New {
    match &old.json {
        Json::Null | Json::Bool(_) | Json::Number(_) => New::stood(old),
        Json::Text(text) => read(old, text, takes, said),
        Json::List(items) => {
            let items = items.iter().map(|item| value(item, takes, said)).collect();
            New::list(items, Origin::of(old))
        }
        Json::Object(members) => {
            let reads = |(key, _): &(String, Old)| key == "$path" || key == EXPRESSION;
            if members.iter().any(reads) {
                return stated(old, members, said);
            }
            let members = members.iter();
            let members = members.map(|(key, member)| (key.clone(), value(member, takes, said)));
            New::object(members.collect(), Origin::of(old))
        }
    }
}

/// Returns what `old`, an object of `members` that holds `$path` or `$expr`, becomes: an expression where that key is its one key and holds a path or an expression's text, and the object as it stood, said to be left, otherwise.
fn stated(old: &Old, members: &[(String, Old)], said: &mut Said) -> New {
    if let [(key, held)] = members {
        match held.text() {
            Some(_) if key == EXPRESSION => return New::stood(old),
            Some(text) => {
                if let Some(path) = path(text) {
                    if path.bracketed {
                        said.changed(held, ChangeWord::IndexReads);
                    }
                    let read = New::text(&path.text, Origin::of(held));
                    return New::object(vec![(EXPRESSION.to_owned(), read)], Origin::of(old));
                }
            }
            None => {}
        }
    }
    said.left(old, LeftWhat::Value);
    New::stood(old)
}

/// Returns what `old`, the text `text` in a field that takes `takes`, becomes.
fn read(old: &Old, text: &str, takes: Takes, said: &mut Said) -> New {
    let from = Origin::of(old);
    if let Some(path) = path(text) {
        said.changed(old, ChangeWord::TextRead);
        if path.bracketed {
            said.changed(old, ChangeWord::IndexReads);
        }
        return New::expression(&path.text, from);
    }
    let template = match slots(text) {
        Slots::None if !text.starts_with(READ) => return New::stood(old),
        Slots::None | Slots::Unread => {
            said.left(old, LeftWhat::Value);
            return New::stood(old);
        }
        Slots::Read(template) => template,
    };
    if template.bracketed() {
        said.changed(old, ChangeWord::IndexReads);
    }
    match takes {
        Takes::Expression => {
            said.changed(old, ChangeWord::TemplateJoined);
            New::expression(&template.joined(), from)
        }
        Takes::Template => New::text(&template.text(), from),
        Takes::Other => {
            said.changed(old, ChangeWord::TemplateKept);
            New::text(&template.text(), from)
        }
    }
}

/// Returns the expression whose text `old` is, as a `transform`'s `expression` is one (converting §3), or, where it is no text, what stood, said to be left.
pub(crate) fn expression(old: &Old, said: &mut Said) -> New {
    if let Some(text) = old.text() {
        return New::expression(text, Origin::of(old));
    }
    said.left(old, LeftWhat::Value);
    New::stood(old)
}
