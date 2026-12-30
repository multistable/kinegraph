// SPDX-License-Identifier: Apache-2.0
//! A statement as the adapter asks it: its text, which names each table with the schema, and its values, each bound as a type of the driver's own and never written into the text.

use std::borrow::Cow;

use postgres::{Statement, ToSql, Type};

/// A value that a statement is given: one of the four kinds that the adapter binds, and no other.
#[derive(Clone, Debug)]
pub(crate) enum Value<'v> {
    /// A text, the caller's or one written for the statement.
    Text(Cow<'v, str>),
    /// A whole number.
    Whole(i64),
    /// A list of texts.
    Texts(Vec<&'v str>),
    /// A list of whole numbers.
    Wholes(Vec<i64>),
}

/// A value with its type, as the driver takes it.
pub(crate) type Parameter<'a> = (&'a (dyn ToSql + Sync), Type);

impl<'v> Value<'v> {
    /// Returns `text` as a value.
    pub(crate) fn text(text: impl Into<Cow<'v, str>>) -> Self {
        Self::Text(text.into())
    }

    /// Returns the value with its type.
    fn parameter(&self) -> Parameter<'_> {
        match self {
            Self::Text(text) => (text, Type::TEXT),
            Self::Whole(number) => (number, Type::INT8),
            Self::Texts(texts) => (texts, Type::TEXT_ARRAY),
            Self::Wholes(numbers) => (numbers, Type::INT8_ARRAY),
        }
    }
}

/// A statement: its text and its values, `$1` first.
#[derive(Clone, Debug)]
pub(crate) struct Asked<'v> {
    /// The text.
    pub(crate) text: String,
    /// The values.
    pub(crate) values: Vec<Value<'v>>,
}

/// Returns whether a row can hold `text`: Postgres keeps no text that holds U+0000, and refuses a statement that is given one. So what is looked for by such a text is not kept, and the database is not asked for it.
pub(crate) fn can_be_kept(text: &str) -> bool {
    !text.contains('\0')
}

/// Returns the values of each of `asked`, in their order, each with its type.
pub(crate) fn parameters<'a>(asked: &'a [Asked<'_>]) -> Vec<Vec<Parameter<'a>>> {
    (asked.iter())
        .map(|asked| asked.values.iter().map(Value::parameter).collect())
        .collect()
}

/// Returns each of `asked` as a statement of the wrapper's, with its values from `parameters`, which [`parameters`] gave of them.
pub(crate) fn statements<'a>(
    asked: &'a [Asked<'_>],
    parameters: &'a [Vec<Parameter<'a>>],
) -> Vec<Statement<'a>> {
    (asked.iter().zip(parameters))
        .map(|(asked, parameters)| Statement {
            text: &asked.text,
            parameters,
        })
        .collect()
}
