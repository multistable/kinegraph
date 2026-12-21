// SPDX-License-Identifier: Apache-2.0
//! A JSON Pointer (RFC 6901): the keys and indexes from the whole of a value down to one value
//! in it, each key escaped, `~` as `~0` and `/` as `~1`.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{self, Deserialize, Deserializer};
use serde::{Serialize, Serializer};

use crate::Step;

/// A JSON Pointer into a value. The empty pointer is the whole value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Pointer(String);

impl Pointer {
    /// Returns the pointer to the whole value, which is empty.
    #[must_use]
    pub fn root() -> Self {
        Self(String::new())
    }

    /// Returns the pointer to the member `key` of the object at this one.
    #[must_use]
    pub fn key(&self, key: &str) -> Self {
        Self(format!(
            "{}/{}",
            self.0,
            key.replace('~', "~0").replace('/', "~1")
        ))
    }

    /// Returns the pointer to the item `index`, from 0, of the list at this one.
    #[must_use]
    pub fn index(&self, index: usize) -> Self {
        Self(format!("{}/{index}", self.0))
    }

    /// Returns the pointer through `steps`, from the whole value, written as one text.
    ///
    /// It is the pointer that [`Pointer::key`] and [`Pointer::index`] build one step at a time from [`Pointer::root`].
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_pointer::{Pointer, Step};
    ///
    /// let pointer = Pointer::of(&[Step::Key("a/b".to_owned()), Step::Index(0)]);
    /// assert_eq!(pointer.as_str(), "/a~1b/0");
    /// assert_eq!(pointer, Pointer::root().key("a/b").index(0));
    /// ```
    #[must_use]
    pub fn of(steps: &[Step]) -> Self {
        let mut text = String::new();
        for step in steps {
            text.push('/');
            match step {
                Step::Key(key) => {
                    for character in key.chars() {
                        match character {
                            '~' => text.push_str("~0"),
                            '/' => text.push_str("~1"),
                            character => text.push(character),
                        }
                    }
                }
                Step::Index(index) => text.push_str(&index.to_string()),
            }
        }
        Self(text)
    }

    /// Returns the pointer as RFC 6901 writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns each step of the pointer, from the whole value down, as its text with `~1` read as `/` and then `~0` as `~`, as RFC 6901 reads them.
    ///
    /// A step is given as text, since the text alone does not tell the key `"0"` from the index 0: [`array_index`](crate::array_index) reads a step as an index where it writes one. The whole value has no step.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_pointer::Pointer;
    ///
    /// let pointer: Pointer = "/m~0n/~01/0".parse()?;
    /// assert_eq!(pointer.steps().collect::<Vec<_>>(), ["m~n", "~1", "0"]);
    /// # Ok::<(), kinegraph_pointer::NotAPointer>(())
    /// ```
    pub fn steps(&self) -> impl Iterator<Item = String> + '_ {
        (self.0.split('/').skip(1)).map(|step| step.replace("~1", "/").replace("~0", "~"))
    }

    /// Returns the pointer whose steps `text` writes, each step read after its `/`, from its start, as RFC 6901 reads one, but for a `~` that neither `0` nor `1` follows: the parse refuses it, and this reads it as itself, with the character after it, which begins no escape. The pointer holds the RFC's text of the steps that were read; text before the first `/`, which no pointer holds, is not read.
    ///
    /// A JSON Schema package writes such a text as the place of a keyword reached through a reference: it writes the reference's target as the schema wrote it, and a schema may name a key that holds `~` with the `~` unescaped, which the package still resolves. This reading is for the paths that such a package writes, and for no other text: a pointer's text from anywhere else is read by the parse, which refuses what is no pointer.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_pointer::Pointer;
    ///
    /// let pointer = Pointer::read_leniently("/$defs/a~b/~1c");
    /// assert_eq!(pointer.as_str(), "/$defs/a~0b/~1c");
    /// assert_eq!(pointer.steps().collect::<Vec<_>>(), ["$defs", "a~b", "/c"]);
    /// ```
    #[must_use]
    pub fn read_leniently(text: &str) -> Self {
        let steps: Vec<Step> = (text.split('/').skip(1))
            .map(|step| Step::Key(read_step_leniently(step)))
            .collect();
        Self::of(&steps)
    }

    /// Returns the pointer that `text` writes, which it keeps, or why it writes none.
    fn written(text: String) -> Result<Self, NotAPointer> {
        if !text.is_empty() && !text.starts_with('/') {
            return Err(NotAPointer::NoSlash);
        }
        let mut characters = text.char_indices();
        while let Some((offset, character)) = characters.next() {
            if character == '~' && !matches!(characters.next(), Some((_, '0' | '1'))) {
                return Err(NotAPointer::Tilde { offset });
            }
        }
        Ok(Self(text))
    }
}

/// Returns a step's text with its escapes read from its start: `~0` as `~`, `~1` as `/`, and a `~` that neither follows as itself, with the character after it, which begins no escape.
fn read_step_leniently(step: &str) -> String {
    let mut read = String::with_capacity(step.len());
    let mut characters = step.chars();
    while let Some(character) = characters.next() {
        if character != '~' {
            read.push(character);
            continue;
        }
        match characters.next() {
            Some('0') | None => read.push('~'),
            Some('1') => read.push('/'),
            Some(other) => read.extend(['~', other]),
        }
    }
    read
}

impl fmt::Display for Pointer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl FromStr for Pointer {
    type Err = NotAPointer;

    /// Reads a pointer as RFC 6901 writes one: empty, or steps each led by `/`, with `~` followed by `0` or `1` alone.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::written(text.to_owned())
    }
}

impl Serialize for Pointer {
    /// Writes the pointer as its text.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Pointer {
    /// Reads a text, and refuses one that writes no pointer, as [`str::parse`] does.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::written(String::deserialize(deserializer)?).map_err(de::Error::custom)
    }
}

impl JsonSchema for Pointer {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Pointer".into()
    }

    /// Returns a string with RFC 6901's form: steps each led by `/`, in which `~` is followed by `0` or `1`.
    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({"type": "string", "pattern": "^(/([^~/]|~[01])*)*$"})
    }
}

/// Why a text writes no pointer, as RFC 6901 writes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAPointer {
    /// It is not empty, and does not start with the `/` that leads each step.
    NoSlash,
    /// The `~` at this byte, counted from 0, is followed by neither `0` nor `1`, and so escapes nothing.
    Tilde {
        /// The byte at which the `~` stands, counted from 0.
        offset: usize,
    },
}

impl fmt::Display for NotAPointer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSlash => formatter.write_str("a JSON Pointer is empty, or starts with `/`"),
            Self::Tilde { offset } => write!(
                formatter,
                "the `~` at byte {offset} is followed by neither `0` nor `1`"
            ),
        }
    }
}

impl std::error::Error for NotAPointer {}
