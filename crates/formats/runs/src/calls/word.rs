// SPDX-License-Identifier: Apache-2.0
//! A word of a set in what a server writes, as a worker of this build reads it: one of this build's words, or one that a later build adds (versions §2).

use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::de::value::StrDeserializer;
use serde::{Deserialize, Deserializer};

/// A word of the set `T`, as a reader of this build reads one in what a server writes: one of this build's words, or a text that is none of them, which a later build of the version may add, and which the reader takes as a name and reads on (versions §2). A value that is no text is no word, and is refused.
///
/// # Examples
///
/// ```
/// use kinegraph_runs::{BeatVerdict, Word};
///
/// let known: Word<BeatVerdict> = serde_json::from_str(r#""stop""#).unwrap();
/// let later: Word<BeatVerdict> = serde_json::from_str(r#""pause""#).unwrap();
/// assert_eq!(known, Word::Known(BeatVerdict::Stop));
/// assert_eq!(later, Word::Later("pause".to_owned()));
/// assert!(serde_json::from_str::<Word<BeatVerdict>>("1").is_err());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Word<T> {
    /// One of this build's words.
    Known(T),
    /// A word that this build does not know, as it was written.
    Later(String),
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Word<T> {
    /// Reads a text, as this build's word where `T` reads it, and as a later word where it does not.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = Cow::<str>::deserialize(deserializer)?;
        let read = T::deserialize(StrDeserializer::<serde::de::value::Error>::new(&text));
        Ok(read.map_or_else(|_| Self::Later(text.into_owned()), Self::Known))
    }
}

impl<T: fmt::Display> fmt::Display for Word<T> {
    /// Writes the word as it is written in a reply.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Known(word) => word.fmt(formatter),
            Self::Later(word) => formatter.write_str(word),
        }
    }
}

impl<T: JsonSchema> JsonSchema for Word<T> {
    /// Is the definition of `T`, closed as this build's writers write it: where a reader reads it, the published file takes a later word beside it.
    fn inline_schema() -> bool {
        T::inline_schema()
    }

    fn schema_name() -> Cow<'static, str> {
        T::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        T::schema_id()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        T::json_schema(generator)
    }
}
