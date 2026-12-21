// SPDX-License-Identifier: Apache-2.0
//! A JSON Pointer (RFC 6901): the keys and indexes from the whole of a value down to one value
//! in it, each key escaped, `~` as `~0` and `/` as `~1`.

use std::fmt;

/// A JSON Pointer into a file's value. The empty pointer is the whole value.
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

    /// Returns the pointer as RFC 6901 writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Pointer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
