// SPDX-License-Identifier: Apache-2.0
//! What converting says of a file as it goes: what may mean something else in the new file than it meant in the old, and what it left as it stood, each with the place in the old file that it is about (converting §2, §4).
//!
//! A thing is said once: two reads of one text that are written `[0]` are one item. The lists are given in the order of the old file, and, of what stands at one place, in the order of converting §4's table; what no place of the old file states, a node that a scenario gives no stub where it states no `on_unstubbed`, stands last, in the order in which it was said, which is the document's.

use output::{ChangeWord, ConvertedChange, ConvertedLeft, LeftWhat};

use crate::old::Old;

/// What was said of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Said {
    /// What may mean something else, each with the byte of the old file at which it stands, the last of all where it stands at none.
    changes: Vec<(usize, ConvertedChange)>,
    /// What was left as it stood, each with the byte of the old file at which it stands.
    left: Vec<(usize, ConvertedLeft)>,
}

impl Said {
    /// Says `change` of `old`.
    pub(crate) fn changed(&mut self, old: &Old, change: ChangeWord) {
        let item = ConvertedChange {
            change,
            line: Some(old.line),
            pointer: Some(old.at.clone()),
            node: None,
        };
        self.changes.push((old.offset, item));
    }

    /// Says that the node `node`, which the old scenario gives no stub, is answered otherwise than under `on_unstubbed`, which the scenario states at `stated` where it states it.
    pub(crate) fn answered_otherwise(&mut self, node: &str, stated: Option<&Old>) {
        let item = ConvertedChange {
            change: ChangeWord::AnsweredOtherwise,
            line: stated.map(|old| old.line),
            pointer: stated.map(|old| old.at.clone()),
            node: Some(node.to_owned()),
        };
        self.changes
            .push((stated.map_or(usize::MAX, |old| old.offset), item));
    }

    /// Says that `old` was left as it stood, since it is `what`.
    pub(crate) fn left(&mut self, old: &Old, what: LeftWhat) {
        let item = ConvertedLeft {
            line: old.line,
            pointer: old.at.clone(),
            what,
        };
        self.left.push((old.offset, item));
    }

    /// Returns the two lists, each in its order and each item of them once.
    pub(crate) fn lists(self) -> (Vec<ConvertedChange>, Vec<ConvertedLeft>) {
        let (mut changes, mut left) = (self.changes, self.left);
        changes.sort_by_key(|(offset, item)| (*offset, item.change));
        changes.dedup();
        left.sort_by_key(|(offset, _)| *offset);
        left.dedup();
        (
            changes.into_iter().map(|(_, item)| item).collect(),
            left.into_iter().map(|(_, item)| item).collect(),
        )
    }
}
