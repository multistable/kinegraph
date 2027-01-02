// SPDX-License-Identifier: Apache-2.0
//! What a position of a configuration takes, which its schema says with `x-takes` (manifest §2).
//!
//! A field marks its position with one of these, as schemars transforms a field's schema:
//!
//! ```
//! # use schemars::JsonSchema;
//! # use serde::Deserialize;
//! /// What a refund takes.
//! #[derive(Deserialize, JsonSchema)]
//! #[serde(deny_unknown_fields)]
//! struct Refund {
//!     /// The order to refund.
//!     #[schemars(transform = kinegraph_sdk::takes::expression)]
//!     order_id: String,
//! }
//! ```
//!
//! The mark covers every position inside the field. A position that no mark covers takes a literal alone.
//!
//! An `Option<String>` takes each mark as a `String` does, since schemars writes its `type` as `["string", "null"]`.
//!
//! A mark on a field of a struct within the configuration is refused by the check (manifest §7, 4), since schemars writes that struct as a definition, and a mark in a definition is not read. Either the configuration's own field is marked with [`expression`], which covers the struct, and an `Option` of it too; or the struct says `#[schemars(inline)]`, so that its schema stands at the field, and each mark in it is read.

use graphs::Takes;
use schemars::Schema;

/// Marks a position that takes a literal or an expression.
pub fn expression(schema: &mut Schema) {
    marked(schema, Takes::Expression);
}

/// Marks a position that takes a literal, a template or an expression. A template gives text, so text fits the position.
pub fn template(schema: &mut Schema) {
    marked(schema, Takes::Template);
}

/// Marks a position that takes the read of a secret, alone.
pub fn secret(schema: &mut Schema) {
    marked(schema, Takes::Secret);
}

/// Writes the mark into a position's schema, by the word that the published language gives it.
fn marked(schema: &mut Schema, takes: Takes) {
    schema.insert("x-takes".to_owned(), takes.word().into());
}
