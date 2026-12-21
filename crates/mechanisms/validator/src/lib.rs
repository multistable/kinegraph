// SPDX-License-Identifier: Apache-2.0
//! A validator of values against a JSON Schema: a schema is read once, as a [`Validator`], and a
//! value is then given every keyword of the schema that it does not meet, each as an [`Unmet`].
//!
//! A schema is read in the draft that its `$schema` names, the 2020-12 draft where it names
//! none, or Draft 7. `format` refuses no value, and neither do `contentMediaType` and
//! `contentEncoding`, in either draft. A pattern is read as the `regex` crate reads one. A
//! `$ref` or a `$dynamicRef` resolves inside the schema or not at all, and nothing is fetched.
//! Only the root states `$schema` and `$id`, so that every keyword stands at a pointer from the
//! root. A schema that cannot be read so is [`Unread`], and says why.
//!
//! The keywords that a value does not meet come in one order: by where they stand in the value,
//! then by where they stand in the schema, each compared step by step, with an index of a list
//! read as a number and a key by its text. The first of them is the one that describes the
//! value.

mod found;
mod pointer;
mod subschemas;
mod unmet;
mod unread;
mod validator;

pub use found::Found;
pub use unmet::Unmet;
pub use unread::Unread;
pub use validator::Validator;
