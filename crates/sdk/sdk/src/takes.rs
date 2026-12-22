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

use schemars::Schema;

/// Marks a position that takes a literal or an expression.
pub fn expression(schema: &mut Schema) {
    marked(schema, "expression");
}

/// Marks a position that takes a literal, a template or an expression. A template gives text, so text fits the position.
pub fn template(schema: &mut Schema) {
    marked(schema, "template");
}

/// Marks a position that takes the read of a secret, alone.
pub fn secret(schema: &mut Schema) {
    marked(schema, "secret");
}

/// The values that `x-takes` holds, each as one of the marks writes it.
pub(crate) const MARKS: [&str; 3] = ["expression", "template", "secret"];

/// Writes the mark into a position's schema.
fn marked(schema: &mut Schema, takes: &str) {
    schema.insert("x-takes".to_owned(), takes.into());
}
