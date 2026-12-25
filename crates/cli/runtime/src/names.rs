// SPDX-License-Identifier: Apache-2.0
//! The names that `describe` answers: those of the six kinds of command line §7, each kind one list, which a build makes as it makes its tree (command line §7).
//!
//! A leaf's names are the paths of the tree, and an event's the names that the tree's leaves list in `events`; the caller hands [`Names::new`] the other four lists, as [`Lists`]: the reasons, the rules of a finding, the settings that a server reads, and the pages of the specification, from which a setting's description and the words of the language are read. Each name of a kind that is no leaf has one sense for each of its rows, and a name's senses come a reason's first, then a rule's, an event's, a setting's and a word's, those of one kind in the order of its list, and a word's in the order of their pages' file names and their rows.

use std::collections::BTreeSet;

use output::{EventName, EventSense, Lasting, ReasonSense, RuleItem, Sense, Senses, SettingSense};

use crate::Tree;
use crate::language::{setting, words};

/// The four lists of names that a caller hands [`Names::new`], each in its order.
#[derive(Clone, Debug, Default)]
pub struct Lists<'p> {
    /// Each reason, by its name, with its sense: the program's own (command line §5), then the API's (API §4).
    pub reasons: Vec<(&'p str, ReasonSense)>,
    /// Each rule that a finding's `rule` names, by its name, with its item, in the order of the list of rules (types §3).
    pub rules: Vec<(&'p str, RuleItem)>,
    /// The name of each setting that a server reads, as a file writes it, in the order of settings §2.
    pub settings: Vec<&'p str>,
    /// Each page of the specification, as its file name and its text.
    pub pages: &'p [(&'p str, &'p str)],
}

/// The names of the six kinds of command line §7, over a tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Names<'t> {
    /// The tree, whose paths are the leaves' names.
    tree: &'t Tree,
    /// Each name of a kind that is no leaf, with one of its senses, in the order in which a name's senses come.
    senses: Vec<(String, Sense)>,
}

impl<'t> Names<'t> {
    /// Returns the names of `tree` and of `lists`: a setting with no row in settings §2 among `lists`' pages has no sense, and so is no name.
    #[must_use]
    pub fn new(tree: &'t Tree, lists: Lists<'_>) -> Self {
        let mut senses: Vec<(String, Sense)> = Vec::new();
        let mut add = |name: &str, sense: Sense| senses.push((name.to_owned(), sense));
        for (name, reason) in lists.reasons {
            add(name, Sense::Reason(reason));
        }
        for (name, rule) in lists.rules {
            add(name, Sense::Rule(rule));
        }
        let events: BTreeSet<EventName> = (tree.leaves().iter())
            .flat_map(|leaf| match &leaf.leaf().lasting {
                Lasting::Stays { events } => events.iter().copied().collect(),
                Lasting::Finishes {
                    result: _,
                    timeout_seconds: _,
                } => Vec::new(),
            })
            .collect();
        for event in events {
            add(event.name(), Sense::Event(EventSense::from(event)));
        }
        for name in lists.settings {
            if let Some(description) = setting(lists.pages, name) {
                add(name, Sense::Setting(SettingSense::new(name, &description)));
            }
        }
        for (names, sense) in words(lists.pages) {
            for name in names {
                add(&name, Sense::Word(sense.clone()));
            }
        }
        Self { tree, senses }
    }

    /// Returns the tree, whose paths are the leaves' names.
    #[must_use]
    pub const fn tree(&self) -> &'t Tree {
        self.tree
    }

    /// Returns the senses of `name`, in their order, where it is a name of a kind that is no leaf.
    #[must_use]
    pub fn senses(&self, name: &str) -> Option<Senses> {
        let found = (self.senses.iter())
            .filter(|(named, _)| named == name)
            .map(|(_, sense)| sense.clone())
            .collect();
        Senses::new(found)
    }

    /// Returns each name of a kind that is no leaf with one of its senses, in the order in which a name's senses come.
    pub fn each(&self) -> impl Iterator<Item = (&str, &Sense)> {
        (self.senses.iter()).map(|(name, sense)| (name.as_str(), sense))
    }

    /// Returns each name, once, with the place of its kind in command line §7's table, a leaf's first: the tree's paths, then each other name by its first sense's kind.
    pub(crate) fn ranked(&self) -> Vec<(usize, &str)> {
        let mut ranked: Vec<(usize, &str)> = (self.tree.leaves().iter())
            .map(|leaf| (0, leaf.leaf().path.as_str()))
            .collect();
        for (name, sense) in self.each() {
            if !ranked.iter().any(|(_, named)| *named == name) {
                ranked.push((rank(sense), name));
            }
        }
        ranked
    }
}

/// Returns the place of `sense`'s kind in command line §7's table, after a leaf's.
const fn rank(sense: &Sense) -> usize {
    match sense {
        Sense::Reason(_) => 1,
        Sense::Rule(_) => 2,
        Sense::Event(_) => 3,
        Sense::Setting(_) => 4,
        Sense::Word(_) => 5,
    }
}
