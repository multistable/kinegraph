// SPDX-License-Identifier: Apache-2.0
//! The fields of an object of the old file as they are converted, one by one, and those of the new object that they become.
//!
//! A field that the page names and that the old file states as `null` is taken as left out (converting §3), but one that the old format required, whose `null` is a value of the wrong form. What is not taken is a field that no row names: it stands in the new object under the name that it had, and is said to be left, or, where a field of the new object has that name, goes, and is said to be dropped, since no object names a key twice.

use output::{ChangeWord, LeftWhat};

use crate::new::{New, Origin};
use crate::old::{Json, Old};
use crate::said::Said;

/// The fields of an old object that no row has taken, in the order of the file.
#[derive(Clone, Debug, Default)]
pub(crate) struct Fields<'o> {
    /// The fields, each with its name.
    rest: Vec<(&'o str, &'o Old)>,
}

impl<'o> Fields<'o> {
    /// Returns the fields of `old`, none taken, where it is an object.
    pub(crate) fn of(old: &'o Old) -> Option<Self> {
        let rest = old.members()?.iter();
        let rest = rest.map(|(key, value)| (key.as_str(), value)).collect();
        Some(Self { rest })
    }

    /// Takes the field `key`, a `null` among its values, where the object states it.
    pub(crate) fn required(&mut self, key: &str) -> Option<&'o Old> {
        let at = self.rest.iter().position(|(name, _)| *name == key)?;
        Some(self.rest.remove(at).1)
    }

    /// Takes the field `key`, where the object states it as anything but `null`.
    pub(crate) fn take(&mut self, key: &str) -> Option<&'o Old> {
        self.required(key).filter(|old| old.json != Json::Null)
    }

    /// Takes the field `key` where the object states it as `null`, which states nothing.
    pub(crate) fn take_null(&mut self, key: &str) {
        self.rest
            .retain(|(name, old)| *name != key || old.json != Json::Null);
    }

    /// Takes the field `key`, which goes, and says so where the object states it.
    pub(crate) fn dropped(&mut self, key: &str, said: &mut Said) {
        if let Some(old) = self.take(key) {
            said.changed(old, ChangeWord::Dropped);
        }
    }

    /// Returns the fields that are not taken, in the order of the file.
    pub(crate) fn rest(self) -> impl Iterator<Item = (&'o str, &'o Old)> {
        self.rest.into_iter()
    }
}

/// The fields of a new object, in their order.
#[derive(Clone, Debug, Default)]
pub(crate) struct Made {
    /// The fields, no name of which stands twice.
    members: Vec<(String, New)>,
}

impl Made {
    /// Adds the field `name`, whose value is `value`.
    pub(crate) fn put(&mut self, name: &str, value: New) {
        self.members.push((name.to_owned(), value));
    }

    /// Adds the field `name` with the value of `old` as it stands, where there is one.
    pub(crate) fn stand(&mut self, name: &str, old: Option<&Old>) {
        if let Some(old) = old {
            self.put(name, New::stood(old));
        }
    }

    /// Adds the field `name`, one that the old format required, with the value of `old` as it stands, where there is one; a `null` is no field left out, and is said to be left.
    pub(crate) fn stand_required(&mut self, name: &str, old: Option<&Old>, said: &mut Said) {
        if let Some(old) = old {
            if old.json == Json::Null {
                said.left(old, LeftWhat::Value);
            }
            self.put(name, New::stood(old));
        }
    }

    /// Returns whether the object has the field `name`.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.members.iter().any(|(field, _)| field == name)
    }

    /// Adds the field `name` with the value of `old` as it stood, which is said to be left, since it is `what`.
    pub(crate) fn leave(&mut self, name: &str, old: &Old, what: LeftWhat, said: &mut Said) {
        said.left(old, what);
        self.put(name, New::stood(old));
    }

    /// Adds the field `name` of `fields`, one that the page names and to which it gives no form here, as it stood and said to be left, where they state it as anything but `null`.
    pub(crate) fn leave_named(&mut self, name: &str, fields: &mut Fields<'_>, said: &mut Said) {
        if let Some(old) = fields.take(name) {
            self.leave(name, old, LeftWhat::Field, said);
        }
    }

    /// Adds each of `fields` that no row took under its own name, as it stood and said to be left, or drops it, and says so, where the object has a field of its name.
    pub(crate) fn leave_rest(&mut self, fields: Fields<'_>, said: &mut Said) {
        for (name, old) in fields.rest() {
            if self.has(name) {
                said.changed(old, ChangeWord::Dropped);
            } else {
                self.leave(name, old, LeftWhat::Field, said);
            }
        }
    }

    /// Returns whether the object has no field.
    pub(crate) fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// Returns the object, which came from `from`.
    pub(crate) fn object(self, from: Origin) -> New {
        New::object(self.members, from)
    }
}
