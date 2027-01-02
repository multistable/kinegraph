// SPDX-License-Identifier: Apache-2.0
//! What a position takes, against the form of the value written there: one table, by which a
//! core kind's field, a field of the configuration of a kind that has a manifest and a
//! predicate's value are judged alike (manifest §2, document §4).
//!
//! | What the position takes | A literal | An expression | An object with `$expr` that is none |
//! |---|---|---|---|
//! | a literal | taken, and refused where any position inside it holds an object with `$expr` | refused, with why it takes none | refused |
//! | an expression | taken; each position inside it takes what it says, and a text that is a path from a source is refused, with the expression meant | parsed | refused |
//! | a template | taken as at a position that takes an expression, but for a text with a slot, which is a template (`template.rs`) | parsed | refused |
//! | a secret | refused | taken where it is the read of a secret, whole (`reads.rs`), and else refused | refused |
//!
//! A predicate's value and an example's configuration take a literal, as a schema does, each
//! with its own reason.
//!
//! A position inside takes what the one that holds it takes, unless it says otherwise with its
//! own `x-takes`, where a schema reaches it (manifest §2). A text with `{{` is a template only at a
//! position that takes one, and at any other it is plain text (document §4). So a field that
//! `x-stated-by` names, which takes no expression (manifest §7, 7), holds a schema in which no
//! position holds an object with `$expr` at any depth: such an object is refused where it stands,
//! where it once passed inside one literal and a run handed it on, never evaluated. Held by
//! `a_field_that_takes_no_expression_holds_none_at_any_depth`.
//!
//! A schema reaches a position inside the one that holds it by `properties`,
//! `additionalProperties`, `prefixItems` and `items` in the 2020-12 draft, and a list of `items`
//! and `additionalItems` in Draft 7, by address alone, as the draft of `config` reads them; and
//! in Draft 7 nothing is read beside a `$ref`, which ignores it (types §2.1). Beside
//! `patternProperties` an object is loose, and the walk stops there. A position that a
//! `$ref` gives, or another keyword beside those, is not reached by this build: an `x-takes` there
//! is refused where the manifest is checked, as `takes/marks.rs` says, and a literal part there is
//! not held. An expression there, where the position that holds it takes a literal, is refused as
//! what this build does not read, never as a position that takes none; and so is a text with `{{`
//! there, whatever the position that holds it takes. The cost is that a template there is refused
//! too, until the position is declared beside that keyword with an `x-takes` of its own.
//! The keywords asked of are those of the schema that holds the position, and none of its own but
//! a `$ref` in Draft 7.
pub(crate) mod marks;

use std::collections::BTreeMap;

use graphs::Rule;
use graphs::Takes as Word;
use pointer::Pointer;
use serde_json::Value;
use validator::Draft;

use super::{Form, expressed, form, no_expression, path_text, reads, template};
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
    /// A literal, a template or an expression, at it and at each position inside it.
    Template,
    /// The read of a secret, alone.
    Secret,
}

impl Takes {
    /// Returns what a position takes whose `x-takes` writes `word` (manifest §2).
    const fn of(word: Word) -> Self {
        match word {
            Word::Expression => Self::Expression,
            Word::Template => Self::Template,
            Word::Secret => Self::Secret,
        }
    }
}

/// Returns what `x-takes` says, by each word that the published language gives it; a position
/// that leaves it out takes what the one that holds it takes, and `config`'s root a literal.
pub(crate) fn said() -> [(&'static str, Takes); Word::ALL.len()] {
    Word::ALL.map(|word| (word.word(), Takes::of(word)))
}

/// Why a position takes a literal alone, which the finding of an expression there says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Because {
    /// The kind's manifest leaves the position without `x-takes`.
    Manifest,
    /// The position holds a schema, which a document writes as a literal.
    Schema,
    /// The position is a predicate's value.
    Predicate,
    /// The position is in an example's configuration, whose reads are resolved (manifest §4).
    Example,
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
            Self::Example => {
                "An example's configuration holds literals alone, and this object is written as \
                 an expression is."
            }
        }
    }
}

/// The keywords beside which a schema may give a member of an object a schema that the check
/// does not reach, in either draft, and in the 2020-12 draft alone.
const MEMBERS: [&[&str]; 2] = [
    &[
        "patternProperties",
        "$ref",
        "allOf",
        "anyOf",
        "oneOf",
        "if",
        "then",
        "else",
        "dependencies",
    ],
    &["$dynamicRef", "dependentSchemas", "unevaluatedProperties"],
];

/// The keywords beside which a schema may give an item of a list a schema that the check does
/// not reach, in either draft, and in the 2020-12 draft alone.
const ITEMS: [&[&str]; 2] = [
    &[
        "$ref", "allOf", "anyOf", "oneOf", "if", "then", "else", "contains",
    ],
    &["$dynamicRef", "unevaluatedItems"],
];

/// What gives a position a schema that the check does not read, as a finding names it, where the
/// schema there, or the one that holds it, is a `$ref` in Draft 7: that draft ignores every keyword
/// beside one, an `x-takes` among them.
const REFERRED: &str = "a \"$ref\" in Draft 7";

/// A position of `config`, where a value stands: the schema that the check reaches it by, and
/// the keyword by which a schema may give it one that the check does not read.
#[derive(Debug, Clone)]
pub(crate) struct Position<'s> {
    /// The schema at the position, an object, `true` or `false`, where the check reaches one;
    /// none where nothing that it reads gives the position a schema.
    schema: Option<&'s Value>,
    /// Where the schema stands in the whole of `config`.
    at: Pointer,
    /// The draft that `config` is read in.
    draft: Draft,
    /// The keyword, quoted, by which a schema may give this position, or one that holds it, a
    /// schema that the check does not read; none where every schema that it may have is read.
    unread: Option<String>,
}

impl<'s> Position<'s> {
    /// Returns the root of `config`, read in the draft that its `$schema` names.
    pub(crate) fn root(config: &'s Value) -> Self {
        let draft = validator::draft(config).unwrap_or(Draft::V202012);
        Self {
            schema: Some(config),
            at: Pointer::root(),
            draft,
            unread: None,
        }
        .referred()
    }

    /// Returns where the schema at the position stands in `config`, which a literal there is
    /// held to; none where the check reaches no schema there.
    pub(crate) fn held_at(&self) -> Option<&Pointer> {
        self.schema.map(|_| &self.at)
    }

    /// Returns what the position's own `x-takes` says; none where it says nothing, or where the
    /// check does not read it: beside a `$ref` in Draft 7, which ignores it.
    pub(crate) fn takes(&self) -> Option<Takes> {
        let said = self.read()?.get("x-takes")?;
        Word::written(said.as_str()?).map(Takes::of)
    }

    /// Returns the keyword, quoted, of a schema that holds the position, which may give it one that
    /// the check does not read; none where no such keyword stands there, or the position's own
    /// `x-takes` is read.
    fn unsaid(&self) -> Option<&str> {
        self.unread.as_deref().filter(|_| self.takes().is_none())
    }

    /// Returns the position of the member `key` of an object that stands here: by `properties`,
    /// and else by `additionalProperties` where no `patternProperties` stands beside it.
    pub(crate) fn member(&self, key: &str) -> Self {
        let Some(schema) = self.read() else {
            return self.beyond();
        };
        let declared = (schema.get("properties")).and_then(|declared| declared.get(key));
        let reached = declared.map(|declared| (declared, vec!["properties", key]));
        self.inside(schema, reached.or_else(|| other(schema)), &MEMBERS)
    }

    /// Returns the position of the item at `index` of a list that stands here: by
    /// `prefixItems` and then `items` in the 2020-12 draft, and by a list of `items` and then
    /// `additionalItems` in Draft 7, or by an `items` that is one schema in either.
    pub(crate) fn item(&self, index: usize) -> Self {
        let Some(schema) = self.read() else {
            return self.beyond();
        };
        let at = index.to_string();
        let (listed, rest) = listing(self.draft, schema);
        let named = listed.and_then(|(listed, keyword)| Some((listed.get(index)?, keyword)));
        let reached = match named {
            Some((item, keyword)) => Some((item, vec![keyword, at.as_str()])),
            None => schema.get(rest).map(|other| (other, vec![rest])),
        };
        self.inside(schema, reached, &ITEMS)
    }

    /// Returns the keywords of the schema at the position that its draft reads: none where it
    /// is no object, or holds a `$ref` in Draft 7, which ignores every keyword beside one.
    fn read(&self) -> Option<&'s serde_json::Map<String, Value>> {
        let schema = self.schema?.as_object()?;
        (self.draft == Draft::V202012 || !schema.contains_key("$ref")).then_some(schema)
    }

    /// Returns the position, inside this one, that `reached` gives, the schema `steps` inside
    /// it, or that nothing gives where it is none; unread where this one is, or where
    /// `holder`, the schema here, holds one of `ways` of its draft.
    fn inside(
        &self,
        holder: &serde_json::Map<String, Value>,
        reached: Option<(&'s Value, Vec<&str>)>,
        ways: &[&[&str]; 2],
    ) -> Self {
        let [both, latest] = ways;
        let drafted: &[&str] = if self.draft == Draft::V202012 {
            latest
        } else {
            &[]
        };
        let way = (both.iter().chain(drafted))
            .find(|way| holder.get(**way).is_some_and(|given| gives(way, given)))
            .map(|way| Value::from(*way).to_string());
        let unread = self.unread.clone().or(way);
        match reached {
            Some((schema, steps)) => Self {
                schema: Some(schema),
                at: steps.iter().fold(self.at.clone(), |at, step| at.key(step)),
                draft: self.draft,
                unread,
            }
            .referred(),
            None => Self {
                schema: None,
                unread,
                ..self.clone()
            },
        }
    }

    /// Returns the position of what stands inside this one, where the check reads no keyword
    /// here: no schema, and unread where this one is.
    fn beyond(&self) -> Self {
        Self {
            schema: None,
            ..self.clone()
        }
    }

    /// Returns this position, unread by its own `$ref` where it holds one in Draft 7, whose target
    /// the check does not read, and by it alone where a keyword of its holder may give it a schema
    /// too: beside the `$ref` no `x-takes` of its own is read.
    fn referred(self) -> Self {
        let holds = (self.schema.and_then(Value::as_object))
            .is_some_and(|schema| schema.contains_key("$ref"));
        match (self.draft, holds) {
            (Draft::V7, true) => Self {
                unread: Some(REFERRED.to_owned()),
                ..self
            },
            (Draft::V7, false) | (Draft::V202012, _) => self,
        }
    }
}

/// Returns the schema that `holder` gives a member that its `properties` do not declare, and the
/// step to it: `additionalProperties`, where no `patternProperties` stands beside it.
fn other(holder: &serde_json::Map<String, Value>) -> Option<(&Value, Vec<&str>)> {
    let other = holder.get("additionalProperties")?;
    (!holder.contains_key("patternProperties")).then(|| (other, vec!["additionalProperties"]))
}

/// Returns the list by which `holder` gives each of the first items its schema, with its keyword,
/// where it has one, and the keyword that gives every item past it, as `draft` reads them.
fn listing(
    draft: Draft,
    holder: &serde_json::Map<String, Value>,
) -> (Option<(&Vec<Value>, &'static str)>, &'static str) {
    match (draft, holder.get("items")) {
        (Draft::V7, Some(Value::Array(listed))) => (Some((listed, "items")), "additionalItems"),
        (Draft::V7, _) => (None, "items"),
        (Draft::V202012, _) => match holder.get("prefixItems") {
            Some(Value::Array(listed)) => (Some((listed, "prefixItems")), "items"),
            _ => (None, "items"),
        },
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
        (Takes::Secret, Form::Expression) => {
            let expression = expressed(findings, at, value)?;
            if reads::secret(expression.parsed()).is_some() {
                Ok(Formed::Expression(expression))
            } else {
                Err(findings.add(at.clone(), Rule::WrongForm, SECRET.to_owned()))
            }
        }
        (Takes::Secret, Form::Literal) => {
            Err(findings.add(at.clone(), Rule::WrongForm, SECRET.to_owned()))
        }
        (
            Takes::Literal(_) | Takes::Expression | Takes::Template | Takes::Secret,
            Form::NoExpression,
        ) => Err(no_expression(findings, at)),
        (Takes::Literal(because), Form::Expression) => Err(if let Some(way) = unsaid(position) {
            findings.add(at.clone(), Rule::NotChecked, unread_expression(way))
        } else {
            let message = because.finding().to_owned();
            findings.add(at.clone(), Rule::ExpressionNotTaken, message)
        }),
        (Takes::Expression | Takes::Template, Form::Expression) => {
            expressed(findings, at, value).map(Formed::Expression)
        }
        (Takes::Literal(_) | Takes::Expression | Takes::Template, Form::Literal) => {
            inside(findings, at, value, takes, position)
        }
    }
}

/// Returns `value`, at `at`, a literal at a position that takes `takes`, each member or item
/// [`formed`] at its own position: a literal whole where none inside holds an expression or a
/// template, and else by each member's or item's form; and a text as [`text`] judges it.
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
                    let position = position.map(|position| position.member(key));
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
                    let position = position.map(|position| position.item(index));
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
        Value::String(text) => self::text(findings, at, text, takes, position),
        Value::Null | Value::Bool(_) | Value::Number(_) => Ok(Formed::Literal(value.clone())),
    }
}

/// Returns the text `text`, at `at`, a position that takes `takes`, by its form: a template
/// where the position takes one and the text has a slot, and else a literal. Refused where the
/// text holds `{{` and a keyword may give the position a schema that the check does not read; and
/// where the position takes an expression, as one that takes a template does, and the literal is a
/// path from a source, with the expression meant.
fn text(
    findings: &mut Findings,
    at: &Pointer,
    text: &str,
    takes: Takes,
    position: Option<&Position<'_>>,
) -> Result<Formed, Refused> {
    if let Some(way) = unsaid(position)
        && ::template::parts(text) != Ok(None)
    {
        return Err(findings.add(at.clone(), Rule::NotChecked, unread_template(way)));
    }
    if takes == Takes::Template
        && let Some(template) = template::template(findings, at, text)?
    {
        return Ok(Formed::Template(template));
    }
    let meant = match takes {
        Takes::Expression | Takes::Template => path_text(text),
        Takes::Literal(_) | Takes::Secret => None,
    };
    match meant {
        Some(meant) => Err(findings.add(at.clone(), Rule::PathAsText, meant)),
        None => Ok(Formed::Literal(Value::from(text))),
    }
}

/// Returns whether `formed` is a literal whole.
fn literal(formed: &Formed) -> bool {
    matches!(formed, Formed::Literal(_))
}

/// Returns whether `given`, the value of the keyword `way` beside a position's holder, may give
/// the position a schema: `dependencies` only where one of its values is a schema, an object or
/// a boolean, since one that is a list of keys gives none; any other keyword always.
fn gives(way: &str, given: &Value) -> bool {
    match (way, given) {
        ("dependencies", Value::Object(dependencies)) => (dependencies.values())
            .any(|dependency| matches!(dependency, Value::Object(_) | Value::Bool(_))),
        (_, _) => true,
    }
}

/// Returns the keyword that may give `position` a schema that the check does not read, as
/// [`Position::unsaid`] gives it: what a text with `{{` is asked of at every position, and an
/// expression at one that takes a literal as far as the check reads `config`. None at no position.
fn unsaid<'p>(position: Option<&'p Position<'_>>) -> Option<&'p str> {
    position.and_then(Position::unsaid)
}

/// Returns the finding of an expression at a position that takes a literal as far as the check
/// reads `config`, where `way`, a keyword, may give it a schema that the check does not read.
fn unread_expression(way: &str) -> String {
    format!(
        "This build does not read whether this position takes an expression, where {way} may \
         give it a schema, and this value is one."
    )
}

/// Returns the finding of a text with `{{` at a position to which `way` may give a schema as
/// [`unread_expression`] says, with the two ways to have what it takes read: declared beside `way`
/// with an `x-takes` of its own, but where `way` is a `$ref` in Draft 7, beside which none is read;
/// and written without `way`.
fn unread_template(way: &str) -> String {
    let mend = if way == REFERRED {
        format!("write the position's schema in the kind's manifest without {way}.")
    } else {
        format!(
            "in the kind's manifest, declare the position beside {way} with an \"x-takes\" of \
             its own, or write its schema without {way}."
        )
    };
    format!(
        "This build does not read whether this position takes a template, where {way} may give \
         it a schema, and this text holds \"{{{{\", which opens a slot in one: {mend}"
    )
}

/// The finding of a value at a position that takes a secret, which is not the read of one.
const SECRET: &str = "A position that takes a secret holds the read of one alone, written \
                      {\"$expr\": \"secrets.<name>\"}, and this value is not one.";
