// SPDX-License-Identifier: Apache-2.0
//! The names that `describe` answers, made as the tree is (command line §7): the program's own reasons and the API's, the rules that a finding names, the settings that a server reads, and the pages of the specification, which the program holds as it is built, and from which a setting's description and the words of the language are read. The events are the tree's.

use cli_runtime::{Lists, Names, Tree};
use graphs::Rule;
use output::{ProgramReason, ProgramReasonItem, Reason, ReasonItem, ReasonSense, RuleItem};

/// Each page of the specification, every file of `docs/spec`, as its file name and its text.
pub(crate) const PAGES: [(&str, &str); 31] = [
    ("access.md", include_str!("../../../../docs/spec/access.md")),
    ("agent.md", include_str!("../../../../docs/spec/agent.md")),
    ("api.md", include_str!("../../../../docs/spec/api.md")),
    ("bounds.md", include_str!("../../../../docs/spec/bounds.md")),
    ("cli.md", include_str!("../../../../docs/spec/cli.md")),
    (
        "contexts.md",
        include_str!("../../../../docs/spec/contexts.md"),
    ),
    (
        "deployments.md",
        include_str!("../../../../docs/spec/deployments.md"),
    ),
    (
        "document.md",
        include_str!("../../../../docs/spec/document.md"),
    ),
    ("errors.md", include_str!("../../../../docs/spec/errors.md")),
    (
        "foundations.md",
        include_str!("../../../../docs/spec/foundations.md"),
    ),
    ("graphs.md", include_str!("../../../../docs/spec/graphs.md")),
    ("intake.md", include_str!("../../../../docs/spec/intake.md")),
    ("kinds.md", include_str!("../../../../docs/spec/kinds.md")),
    ("local.md", include_str!("../../../../docs/spec/local.md")),
    (
        "machine.md",
        include_str!("../../../../docs/spec/machine.md"),
    ),
    (
        "manifest.md",
        include_str!("../../../../docs/spec/manifest.md"),
    ),
    ("pack.md", include_str!("../../../../docs/spec/pack.md")),
    (
        "principals.md",
        include_str!("../../../../docs/spec/principals.md"),
    ),
    (
        "providers.md",
        include_str!("../../../../docs/spec/providers.md"),
    ),
    ("record.md", include_str!("../../../../docs/spec/record.md")),
    (
        "rehearsals.md",
        include_str!("../../../../docs/spec/rehearsals.md"),
    ),
    (
        "releases.md",
        include_str!("../../../../docs/spec/releases.md"),
    ),
    ("runs.md", include_str!("../../../../docs/spec/runs.md")),
    (
        "scenario.md",
        include_str!("../../../../docs/spec/scenario.md"),
    ),
    (
        "security.md",
        include_str!("../../../../docs/spec/security.md"),
    ),
    (
        "settings.md",
        include_str!("../../../../docs/spec/settings.md"),
    ),
    ("starts.md", include_str!("../../../../docs/spec/starts.md")),
    (
        "temporal.md",
        include_str!("../../../../docs/spec/temporal.md"),
    ),
    ("types.md", include_str!("../../../../docs/spec/types.md")),
    (
        "versions.md",
        include_str!("../../../../docs/spec/versions.md"),
    ),
    ("worker.md", include_str!("../../../../docs/spec/worker.md")),
];

/// Returns the names of the six kinds over `tree`, of the program's reasons, rules, settings and `pages`.
pub(crate) fn names<'t>(tree: &'t Tree, pages: &[(&str, &str)]) -> Names<'t> {
    let program = (ProgramReason::ALL.into_iter()).map(|reason| {
        (
            reason.name(),
            ReasonSense::Program(ProgramReasonItem::from(reason)),
        )
    });
    let server = (Reason::ALL.into_iter())
        .map(|reason| (reason.name(), ReasonSense::Server(ReasonItem::from(reason))));
    let rules = (Rule::ALL.iter().copied()).map(|rule| (rule.name(), RuleItem::from(rule)));
    let lists = Lists {
        reasons: program.chain(server).collect(),
        rules: rules.collect(),
        settings: settings::names().collect(),
        pages,
    };
    Names::new(tree, lists)
}

#[cfg(test)]
mod tests {
    use cli_runtime::{Misread, Names, description_line, unread};
    use output::{Described, ProgramReason, Sense, Senses};

    use super::{PAGES, names};
    use crate::describe::program;
    use crate::leaves::tree;

    /// Words that name nothing of the six kinds, which `describe` refuses: a run's id, an exit's class, a principal's kind that no row defines, a leaf's effect, and a rule that no build has.
    const NOT_NAMES: [&str; 5] = [
        "run_01JF8ZQ0V7Q3",
        "usage",
        "caller",
        "destructive",
        "not_toml",
    ];

    /// What the census finds of a name.
    #[derive(Debug, PartialEq, Eq)]
    enum Fault {
        /// The name of one of the six kinds is refused.
        Refused(String),
        /// It is answered with something other than its leaf and its senses, each row that it matches once, in their order.
        Unlike(String),
        /// Its line is past the bound of a result's line.
        PastBound(String),
        /// A word that names nothing is answered.
        Answered(String),
    }

    /// Returns what the program's `describe` answers for `name`.
    fn described(names: &Names<'_>, name: Option<&str>) -> Result<Described, Misread> {
        cli_runtime::describe(names, program(), name)
    }

    /// Returns what the census row **names are described** finds of `describe` over `names`: every name of the six kinds answered, with exactly its leaf and its senses, in a line within its bound, and each of [`NOT_NAMES`] refused as `unknown_leaf`.
    fn undescribed(
        names: &Names<'_>,
        describe: impl Fn(&Names<'_>, Option<&str>) -> Result<Described, Misread>,
    ) -> Vec<Fault> {
        let mut asked: Vec<&str> = (names.tree().leaves().iter())
            .map(|leaf| leaf.leaf().path.as_str())
            .collect();
        for (name, _) in names.each() {
            if !asked.contains(&name) {
                asked.push(name);
            }
        }
        let mut faults = Vec::new();
        for name in asked {
            let Ok(found) = describe(names, Some(name)) else {
                faults.push(Fault::Refused(name.to_owned()));
                continue;
            };
            if !answers(names, name, &found) {
                faults.push(Fault::Unlike(name.to_owned()));
            }
            let line = description_line(names.tree(), Some(name), &found);
            if line.and_then(|line| line.text()).is_err() {
                faults.push(Fault::PastBound(name.to_owned()));
            }
        }
        for word in NOT_NAMES {
            let refused = describe(names, Some(word)).err();
            if refused.map(|misread| misread.refusal().reason()) != Some(ProgramReason::UnknownLeaf)
            {
                faults.push(Fault::Answered(word.to_owned()));
            }
        }
        faults
    }

    /// Returns whether `found` is what `name` is answered with: its leaf, where it is a path, and each sense of the rows that it matches, in their order.
    fn answers(names: &Names<'_>, name: &str, found: &Described) -> bool {
        let senses: Vec<&Sense> = (names.each())
            .filter(|(named, _)| *named == name)
            .map(|(_, sense)| sense)
            .collect();
        let same = |given: Option<&Senses>| {
            let given: Vec<&Sense> = given.map_or(&[][..], Senses::senses).iter().collect();
            given == senses
        };
        match (names.tree().leaf(name), found) {
            (
                Some(leaf),
                Described::Leaf {
                    leaf: answered,
                    senses,
                },
            ) => **answered == *leaf && same(senses.as_ref()),
            (None, Described::Senses { senses }) => same(Some(senses)),
            (Some(_) | None, _) => false,
        }
    }

    /// Every name of the six kinds is answered with exactly its leaf and its senses, in a line within its bound, and words that name nothing are refused.
    ///
    /// Scenario: the census row **names are described** judges the program's `describe` over its tree, its lists and its pages.
    ///
    /// Expected behavior:
    /// - it finds nothing.
    #[test]
    fn names_are_described() {
        let tree = tree().unwrap();
        assert_eq!(undescribed(&names(&tree, &PAGES), described), []);
    }

    /// The census finds each wrong planted in `describe` or in a page, and that wrong alone.
    ///
    /// Scenario: the census judges a `describe` that drops the last sense of `check`; one that answers `usage` with `check`'s senses; one that refuses `space`; and the program's `describe` over the pages and one planted with a row of 9,000 bytes, of the word `long`.
    ///
    /// Expected behavior:
    /// - it finds `check` unlike its senses, `usage` answered, `space` refused, and `long` past the bound, each alone.
    #[test]
    fn the_census_finds_each_planted_wrong() {
        let tree = tree().unwrap();
        let names = names(&tree, &PAGES);
        let check = |names: &Names<'_>| match described(names, Some("check")) {
            Ok(Described::Senses { senses }) => senses,
            other => panic!("{other:?}"),
        };
        let drops = |names: &Names<'_>, name: Option<&str>| match name {
            Some("check") => {
                let mut senses = check(names).senses().to_vec();
                senses.pop();
                let senses = Senses::new(senses).unwrap();
                Ok(Described::Senses { senses })
            }
            _ => described(names, name),
        };
        let usage = |names: &Names<'_>, name: Option<&str>| match name {
            Some("usage") => Ok(Described::Senses {
                senses: check(names),
            }),
            _ => described(names, name),
        };
        let space = |names: &Names<'_>, name: Option<&str>| match name {
            Some("space") => described(names, Some("usage")),
            _ => described(names, name),
        };
        let long = format!(
            "## 1. Words\n\n| Word | Meaning |\n|---|---|\n| **long** | {} |\n",
            "a".repeat(9_000)
        );
        let planted: Vec<(&str, &str)> = PAGES
            .into_iter()
            .chain([("zz.md", long.as_str())])
            .collect();

        assert_eq!(
            undescribed(&names, drops),
            [Fault::Unlike("check".to_owned())]
        );
        assert_eq!(
            undescribed(&names, usage),
            [Fault::Answered("usage".to_owned())]
        );
        assert_eq!(
            undescribed(&names, space),
            [Fault::Refused("space".to_owned())]
        );
        assert_eq!(
            undescribed(&super::names(&tree, &planted), described),
            [Fault::PastBound("long".to_owned())]
        );
    }

    /// Every row of a table of words on the pages is of a form that the reader knows: it gives a sense, or it is of a form that gives none.
    ///
    /// Scenario: the reader reads every page of the specification.
    ///
    /// Expected behavior:
    /// - no row is unread; a row that is names its page and itself.
    #[test]
    fn every_row_of_the_pages_is_read() {
        assert_eq!(unread(&PAGES), Vec::<String>::new());
    }

    /// The pages that the program holds are every file of the specification's folder.
    ///
    /// Scenario: the files of `docs/spec` are listed, and so are the program's pages.
    ///
    /// Expected behavior:
    /// - the two lists are the same, byte by byte, in the order of their names.
    #[test]
    fn the_pages_are_every_file_of_the_specification() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../docs/spec");
        let mut files: Vec<String> = (std::fs::read_dir(folder).unwrap())
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        let pages: Vec<&str> = PAGES.iter().map(|(file, _)| *file).collect();
        assert_eq!(files, pages);
    }

    /// No row of a page's Words gives as its meaning a link alone: a row that points to the page that defines its word stands in a table that gives none.
    ///
    /// Scenario: each word's sense read from the pages, other than a row of contexts §3.
    ///
    /// Expected behavior:
    /// - none's `meaning` is one link and nothing else.
    #[test]
    fn no_meaning_is_a_link_alone() {
        let tree = tree().unwrap();
        let names = names(&tree, &PAGES);
        let bare: Vec<String> = (names.each())
            .filter_map(|(_, sense)| match sense {
                Sense::Word(word) => Some(serde_json::to_value(word).unwrap()),
                Sense::Reason(_) | Sense::Rule(_) | Sense::Event(_) | Sense::Setting(_) => None,
            })
            .filter(|word| word.get("part").is_none())
            .map(|word| word["meaning"].as_str().unwrap().to_owned())
            .filter(|meaning| {
                meaning.starts_with('[')
                    && meaning.ends_with(')')
                    && meaning.matches("](").count() == 1
            })
            .collect();
        assert_eq!(bare, Vec::<String>::new());
    }
}
