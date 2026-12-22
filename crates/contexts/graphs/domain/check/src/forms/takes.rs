// SPDX-License-Identifier: Apache-2.0
//! What a position takes, against the form of the value written there: one table, by which a
//! core kind's field, a field of an effect's configuration and a predicate's value are judged
//! alike (manifest §2, document §4).
//!
//! | What the position takes | A literal | An expression | An object with `$expr` that is none |
//! |---|---|---|---|
//! | a literal | taken, and refused where any position inside it holds an object with `$expr` | refused, with why it takes none | refused |
//! | an expression | taken; each position inside it takes what it says, and a text that is a path from a source is refused, with the expression meant | parsed | refused |
//! | a template, a secret | refused as not checked | refused as not checked | refused as not checked |
//!
//! A position inside takes what the one that holds it takes, unless it says otherwise with its
//! own `x-takes`, where a schema reaches it (manifest §2). So a field that `x-stated-by` names,
//! which takes no expression (manifest §7, 7), holds a schema in which no position holds an
//! object with `$expr` at any depth: such an object is refused where it stands, where it once
//! passed inside one literal and a run handed it on, never evaluated. Held by
//! `a_field_that_takes_no_expression_holds_none_at_any_depth`.
//!
//! A schema reaches a position inside the one that holds it by `properties`,
//! `additionalProperties`, `prefixItems`, `items` and `additionalItems`, by address alone; a
//! position that `patternProperties` or a `$ref` would give is not reached, and what is written
//! there is judged by what the position that holds it takes.

use std::collections::BTreeMap;

use pointer::Pointer;
use serde_json::Value;

use super::{Form, NO_EXPRESSION, expressed, form, path_text};
use crate::findings::{Findings, Refused};
use crate::graph::Formed;

/// What a position takes (manifest §2, document §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Takes {
    /// A literal alone, where no position inside holds an object with `$expr`, for the reason
    /// that an expression there is refused with.
    Literal(Because),
    /// A literal or an expression, at it and at each position inside it.
    Expression,
    /// A literal, a template or an expression.
    Template,
    /// The read of a secret, alone.
    Secret,
}

/// What `x-takes` says, by name; a position that leaves it out takes what the one that holds it
/// takes, and `config`'s root a literal.
pub(crate) const TAKES: [(&str, Takes); 3] = [
    ("expression", Takes::Expression),
    ("template", Takes::Template),
    ("secret", Takes::Secret),
];

/// Why a position takes a literal alone, which the finding of an expression there says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Because {
    /// The kind's manifest leaves the position without `x-takes`.
    Manifest,
    /// The position holds a schema, which a document writes as a literal.
    Schema,
    /// The position is a predicate's value.
    Predicate,
}

impl Because {
    /// Returns the finding of an expression at a position that takes none, for this reason.
    fn finding(self) -> &'static str {
        match self {
            Self::Manifest => {
                "This position takes no expression, as the kind's manifest leaves it without \
                 \"x-takes\", and this value is one: write a literal."
            }
            Self::Schema => {
                "A schema is a literal, which holds no expression at any position inside it, and \
                 this object is one."
            }
            Self::Predicate => {
                "A predicate's value is a literal, and this object is an expression."
            }
        }
    }
}

/// A position of a schema, where the check reaches the one at which a value stands: the
/// position's schema, and where it stands in the schema that holds it.
#[derive(Debug, Clone)]
pub(crate) struct Position<'s> {
    /// The schema at the position: an object, or `true` or `false`.
    pub(crate) schema: &'s Value,
    /// Where it stands in the whole schema.
    pub(crate) at: Pointer,
}

impl<'s> Position<'s> {
    /// Returns what the position's own `x-takes` says; none where it says nothing.
    pub(crate) fn takes(&self) -> Option<Takes> {
        let said = self.schema.get("x-takes")?;
        TAKES
            .into_iter()
            .find(|(name, _)| said.as_str() == Some(name))
            .map(|(_, takes)| takes)
    }

    /// Returns the position of the member `key` of an object that stands here, where the
    /// schema reaches it: by `properties`, and else by `additionalProperties` where no
    /// `patternProperties` stands beside it.
    pub(crate) fn member(&self, key: &str) -> Option<Self> {
        let schema = self.schema.as_object()?;
        let declared = schema
            .get("properties")
            .and_then(|declared| declared.get(key));
        if let Some(declared) = declared {
            return Some(self.inside(declared, &["properties", key]));
        }
        if schema.contains_key("patternProperties") {
            return None;
        }
        let other = schema.get("additionalProperties")?;
        Some(self.inside(other, &["additionalProperties"]))
    }

    /// Returns the position of the item at `index` of a list that stands here, where the schema
    /// reaches it: by `prefixItems` and then `items`, or by a list of `items` and then
    /// `additionalItems`, as Draft 7 writes them, or by `items`.
    pub(crate) fn item(&self, index: usize) -> Option<Self> {
        let schema = self.schema.as_object()?;
        let at = index.to_string();
        let (listed, rest) = match (schema.get("prefixItems"), schema.get("items")) {
            (Some(Value::Array(listed)), _) => (Some((listed, "prefixItems")), "items"),
            (_, Some(Value::Array(listed))) => (Some((listed, "items")), "additionalItems"),
            (_, _) => (None, "items"),
        };
        let named = listed.and_then(|(listed, keyword)| Some((listed.get(index)?, keyword)));
        match named {
            Some((item, keyword)) => Some(self.inside(item, &[keyword, &at])),
            None => schema.get(rest).map(|other| self.inside(other, &[rest])),
        }
    }

    /// Returns the position of `schema`, which stands `steps` inside this one.
    fn inside(&self, schema: &'s Value, steps: &[&str]) -> Self {
        let at = steps.iter().fold(self.at.clone(), |at, step| at.key(step));
        Self { schema, at }
    }
}

/// Returns `value`, at `at`, by its form, judged as its position takes it: `takes`, or what
/// `position`'s own `x-takes` says where a schema reaches it. Refused, with a finding at each
/// fault inside it, as the table of this module says.
pub(crate) fn formed(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
    takes: Takes,
    position: Option<&Position<'_>>,
) -> Result<Formed, Refused> {
    let takes = position.and_then(Position::takes).unwrap_or(takes);
    match (takes, form(value)) {
        (Takes::Template, _) => Err(unchecked(findings, at, "\"template\"")),
        (Takes::Secret, _) => Err(unchecked(findings, at, "\"secret\"")),
        (Takes::Literal(_) | Takes::Expression, Form::NoExpression) => {
            Err(findings.add(at.clone(), NO_EXPRESSION.to_owned()))
        }
        (Takes::Literal(because), Form::Expression) => {
            Err(findings.add(at.clone(), because.finding().to_owned()))
        }
        (Takes::Expression, Form::Expression) => {
            expressed(findings, at, value).map(Formed::Expression)
        }
        (Takes::Literal(_) | Takes::Expression, Form::Literal) => {
            inside(findings, at, value, takes, position)
        }
    }
}

/// Returns `value`, at `at`, a literal at a position that takes `takes`, each member or item
/// [`formed`] at its own position: a literal whole where none inside holds an expression, and
/// else by each member's or item's form.
fn inside(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
    takes: Takes,
    position: Option<&Position<'_>>,
) -> Result<Formed, Refused> {
    match value {
        Value::Object(object) => {
            let members: Vec<_> = object
                .iter()
                .map(|(key, member)| {
                    let position = position.and_then(|position| position.member(key));
                    let at = at.key(key);
                    let formed = formed(findings, &at, member, takes, position.as_ref())?;
                    Ok((key.clone(), formed))
                })
                .collect();
            let members = members.into_iter().collect::<Result<BTreeMap<_, _>, _>>()?;
            Ok(if members.values().all(literal) {
                Formed::Literal(value.clone())
            } else {
                Formed::Object(members)
            })
        }
        Value::Array(items) => {
            let items: Vec<_> = items
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    let position = position.and_then(|position| position.item(index));
                    let at = at.index(index);
                    formed(findings, &at, item, takes, position.as_ref())
                })
                .collect();
            let items = items.into_iter().collect::<Result<Vec<_>, _>>()?;
            Ok(if items.iter().all(literal) {
                Formed::Literal(value.clone())
            } else {
                Formed::List(items)
            })
        }
        Value::String(text) => match path_text(text).filter(|_| takes == Takes::Expression) {
            Some(meant) => Err(findings.add(at.clone(), meant)),
            None => Ok(Formed::Literal(value.clone())),
        },
        Value::Null | Value::Bool(_) | Value::Number(_) => Ok(Formed::Literal(value.clone())),
    }
}

/// Returns whether `formed` is a literal whole.
fn literal(formed: &Formed) -> bool {
    matches!(formed, Formed::Literal(_))
}

/// Adds the finding, at `at`, of what a position that takes `what`, a template or a secret,
/// holds: this build does not check it.
fn unchecked(findings: &mut Findings, at: &Pointer, what: &str) -> Refused {
    let message = format!("This build does not check what a position that takes a {what} holds.");
    findings.add(at.clone(), message)
}
