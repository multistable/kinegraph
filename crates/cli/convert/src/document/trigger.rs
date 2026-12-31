// SPDX-License-Identifier: Apache-2.0
//! A trigger of the old format, a node of the type `source` (converting §3): its kind by the type that its `source` holds, and its own fields, which it states in `source` or beside it.
//!
//! What the old format stamped on it goes without a word, but a stamp of its id that does not repeat the node's. A `source` to whose type the page gives no kind is left, whole, under `with`, whatever `--kind` names.

use output::{ChangeWord, LeftWhat};

use super::node::Kind;
use super::{Around, object};
use crate::fields::{Fields, Made};
use crate::kinds::SOURCE;
use crate::new::{New, Origin};
use crate::old::Old;
use crate::said::Said;
use crate::value::{Takes, value};

/// The methods of a request that a webhook's trigger takes (starts §4.1).
const METHODS: [&str; 3] = ["POST", "PUT", "PATCH"];

/// The fields of an old proof by a signature that this format has under the same names (starts §4.2).
const SIGNATURE: [&str; 6] = [
    "algorithm",
    "header_name",
    "signature_format",
    "signed_payload_format",
    "timestamp_header",
    "timestamp_tolerance_seconds",
];

/// The fields of an old trigger, those of its `source` and those that the node states beside it.
struct Own<'o> {
    /// Those of `source`.
    source: Fields<'o>,
    /// Those beside it.
    beside: Fields<'o>,
}

impl<'o> Own<'o> {
    /// Takes the field `key`, of `source` where it states it, and otherwise of the node.
    fn take(&mut self, key: &str) -> Option<&'o Old> {
        self.source.take(key).or_else(|| self.beside.take(key))
    }
}

/// Adds to `with` the own fields of the trigger whose fields that are not taken are `fields`, and which stands at `node`, whose id is `id` and which has `around` it, gives `description` the trigger's own where the node states none, and returns its kind.
pub(super) fn trigger<'o>(
    (mut fields, node): (Fields<'o>, &'o Old),
    description: &mut Option<&'o Old>,
    (id, around): (Option<&str>, &Around<'_>),
    with: &mut Made,
    said: &mut Said,
) -> Kind<'o> {
    let source = fields.required(SOURCE);
    let mut inside = source.and_then(Fields::of).unwrap_or_default();
    let stated = inside.required("type");
    let kind = match stated.and_then(Old::text) {
        Some("direct" | "phone_call") => "on_start@1",
        Some("call") => "on_call@1",
        Some("webhook") => "on_webhook@1",
        Some(_) | None => {
            with.stand(SOURCE, source);
            for (name, old) in fields.rest() {
                with.stand(name, Some(old));
            }
            return Kind::Left(stated.or(source).unwrap_or(node));
        }
    };
    let mut own = Own {
        source: inside,
        beside: fields,
    };
    for stamp in ["_id", "id"] {
        for fields in [&mut own.source, &mut own.beside] {
            let repeats = |old: &&Old| id.is_some() && old.text() == id;
            if let Some(old) = fields.take(stamp).filter(|old| !repeats(old)) {
                said.changed(old, ChangeWord::Dropped);
            }
        }
    }
    for stamp in ["created_at", "updated_at"] {
        for fields in [&mut own.source, &mut own.beside] {
            let _written_by_no_author = fields.take(stamp);
        }
    }
    if kind == "on_webhook@1" {
        webhook(&mut own, description, around, with, said);
    } else {
        with.leave_named("input_mapping", &mut own.source, said);
    }
    with.leave_rest(own.source, said);
    with.leave_rest(own.beside, said);
    Kind::Is(kind.to_owned())
}

/// Adds to `with` the own fields of a webhook's trigger, `own`, and gives `description` the trigger's own where the node states none.
fn webhook<'o>(
    own: &mut Own<'o>,
    description: &mut Option<&'o Old>,
    around: &Around<'_>,
    with: &mut Made,
    said: &mut Said,
) {
    match own.take("slug") {
        Some(slug) => match slug.text() {
            Some(text) => with.put("slug", New::text(&text.to_lowercase(), Origin::of(slug))),
            None => with.leave("slug", slug, LeftWhat::Value, said),
        },
        None => {
            if let Some(name) = around.name {
                with.put("slug", New::text(&name.to_lowercase(), Origin::NOTHING));
            }
        }
    }
    super::each(
        "methods",
        own.take("allowed_methods"),
        with,
        said,
        |method, said| {
            if !method.text().is_some_and(|text| METHODS.contains(&text)) {
                said.left(method, LeftWhat::Value);
            }
            New::stood(method)
        },
    );
    if let Some(auth) = own.take("auth") {
        with.put("auth", proof(auth, said));
    }
    let mapping = own.take("input_mapping");
    let mut input = Made::default();
    if let Some(mapping) = mapping {
        input.put("data", value(mapping, Takes::Expression, said));
    }
    let from = mapping.map_or(Origin::NOTHING, Origin::of);
    with.put("input_mapping", input.object(from));
    if let Some(content_type) = own.take("content_type")
        && !content_type.text().is_some_and(is_json)
    {
        with.leave("content_type", content_type, LeftWhat::Field, said);
    }
    if let Some(stated) = own.source.take("description") {
        if description.is_some() {
            said.changed(stated, ChangeWord::Dropped);
        } else {
            *description = Some(stated);
        }
    }
}

/// Returns whether `text`, the type of a body, says JSON, whatever its parameters: `application/json`, one that ends in `+json`, or the word alone.
fn is_json(text: &str) -> bool {
    let named = text.split(';').next().unwrap_or_default().trim();
    let named = named.to_ascii_lowercase();
    named == "json" || named == "application/json" || named.ends_with("+json")
}

/// Returns the proof of the sender that `old`, an old `auth`, becomes, where it names its secret by a key; or `old` as it stood, said to be left, where it asks for no proof, holds the credential itself, or is of a form that no row names.
fn proof(old: &Old, said: &mut Said) -> New {
    let of = old.member("type").and_then(Old::text).and_then(|named| {
        let (key, field) = match named {
            "bearer" => ("bearer", "token"),
            "hmac" => ("hmac", "secret"),
            _ => return None,
        };
        let [(name, secret)] = old.member(field)?.members()? else {
            return None;
        };
        secret.text().filter(|_| name == "key")?;
        Some((key, field, secret))
    });
    let Some((key, field, secret)) = of else {
        said.left(old, LeftWhat::Value);
        return New::stood(old);
    };
    let held = object(old, said, |fields, made, _| {
        let _taken = (fields.take("type"), fields.take(field));
        made.stand("secret", Some(secret));
        if key == "hmac" {
            for name in SIGNATURE {
                made.stand(name, fields.take(name));
            }
        }
    });
    New::object(vec![(key.to_owned(), held)], Origin::of(old))
}
