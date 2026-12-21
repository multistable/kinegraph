// SPDX-License-Identifier: Apache-2.0
//! A JSON Pointer (RFC 6901): the keys and indexes from the whole of a value down to one value
//! in it, each key escaped, `~` as `~0` and `/` as `~1`.

use std::fmt;

/// A JSON Pointer into a file's value. The empty pointer is the whole value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Pointer(String);

/// One step of a pointer, as a walk of a value keeps it: a key of an object, or an index of a
/// list.
pub(crate) enum Step {
    /// A key, as it is, its escapes read.
    Key(String),
    /// An index, from 0.
    Index(usize),
}

impl Pointer {
    /// Returns the pointer to the whole value, which is empty.
    #[must_use]
    pub fn root() -> Self {
        Self(String::new())
    }

    /// Returns the pointer to the member `key` of the object at this one.
    #[must_use]
    pub fn key(&self, key: &str) -> Self {
        Self(format!("{}/{}", self.0, escaped(key)))
    }

    /// Returns the pointer to the item `index`, from 0, of the list at this one.
    #[must_use]
    pub fn index(&self, index: usize) -> Self {
        Self(format!("{}/{index}", self.0))
    }

    /// Returns the pointer as RFC 6901 writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the pointer that `steps` take from the whole value, written once.
    pub(crate) fn of(steps: &[Step]) -> Self {
        let mut written = String::new();
        for step in steps {
            written.push('/');
            match step {
                Step::Key(key) => written.push_str(&escaped(key)),
                Step::Index(index) => written.push_str(&index.to_string()),
            }
        }
        Self(written)
    }

    /// Returns each step of the pointer, from the whole value down, as RFC 6901 reads it: `~1`
    /// as `/`, then `~0` as `~`.
    pub(crate) fn steps(&self) -> impl Iterator<Item = String> + '_ {
        self.0
            .split('/')
            .skip(1)
            .map(|step| step.replace("~1", "/").replace("~0", "~"))
    }
}

/// Returns `key` as a pointer writes it: `~` as `~0`, then `/` as `~1`.
fn escaped(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

impl fmt::Display for Pointer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
