// SPDX-License-Identifier: Apache-2.0
//! The names that `describe` answers, made as the tree is (command line §7): the program's own reasons and the API's, the rules that a finding names, the settings that a server reads, and the pages of the specification, which the program holds as it is built, and from which a setting's description and the words of the language are read. The events are the tree's.

use cli_runtime::{Lists, Names, Tree};
use graphs::Rule;
use output::{ProgramReason, ProgramReasonItem, Reason, ReasonItem, ReasonSense, RuleItem};

/// Returns a page of the specification as its file name and its text, the file named once.
macro_rules! page {
    ($file:literal) => {
        (
            $file,
            include_str!(concat!("../../../../docs/spec/", $file)),
        )
    };
}

/// Each page of the specification, every file of `docs/spec` whose name ends in `.md`, as its file name and its text.
pub(crate) const PAGES: [(&str, &str); 33] = [
    page!("access.md"),
    page!("agent.md"),
    page!("api.md"),
    page!("bounds.md"),
    page!("cli.md"),
    page!("contexts.md"),
    page!("converting.md"),
    page!("deployments.md"),
    page!("document.md"),
    page!("errors.md"),
    page!("foundations.md"),
    page!("graphs.md"),
    page!("intake.md"),
    page!("kinds.md"),
    page!("local.md"),
    page!("machine.md"),
    page!("manifest.md"),
    page!("pack.md"),
    page!("principals.md"),
    page!("project.md"),
    page!("providers.md"),
    page!("record.md"),
    page!("rehearsals.md"),
    page!("releases.md"),
    page!("runs.md"),
    page!("scenario.md"),
    page!("security.md"),
    page!("settings.md"),
    page!("starts.md"),
    page!("temporal.md"),
    page!("types.md"),
    page!("versions.md"),
    page!("worker.md"),
];

/// Returns the names of the six kinds over `tree`, of the program's reasons, rules, settings and `pages`.
pub(crate) fn names<'t>(tree: &'t Tree, pages: &[(&str, &str)]) -> Names<'t> {
    Names::new(tree, lists(pages))
}

/// Returns the lists that the program hands its names: its reasons and the API's, its rules, its settings, and `pages`.
fn lists<'p>(pages: &'p [(&'p str, &'p str)]) -> Lists<'p> {
    let program = (ProgramReason::ALL.into_iter()).map(|reason| {
        (
            reason.name(),
            ReasonSense::Program(ProgramReasonItem::from(reason)),
        )
    });
    let server = (Reason::ALL.into_iter())
        .map(|reason| (reason.name(), ReasonSense::Server(ReasonItem::from(reason))));
    let rules = (Rule::ALL.iter().copied()).map(|rule| (rule.name(), RuleItem::from(rule)));
    Lists {
        reasons: program.chain(server).collect(),
        rules: rules.collect(),
        settings: settings::names().collect(),
        pages,
    }
}

#[cfg(test)]
mod tests {
    use cli_runtime::{Lists, Misread, Names, Tree, description_line, unread};
    use graphs::Rule;
    use output::{Described, Lasting, ProgramReason, Reason, Sense, Senses};

    use super::{PAGES, lists, names};
    use crate::describe::program;
    use crate::leaves::tree;

    /// Words that name nothing of the six kinds, which `describe` refuses: a run's id, an exit's class, a value of a refusal's `answers`, a leaf's effect, and a `why` of `file_unreadable` (command line §5).
    const NOT_NAMES: [&str; 5] = [
        "run_01JF8ZQ0V7Q3",
        "usage",
        "caller",
        "destructive",
        "not_toml",
    ];

    /// The kind of a name, as command line §7's table gives it.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Kind {
        /// A leaf's path.
        Leaf,
        /// A reason, the program's own or the API's.
        Reason,
        /// A rule that a finding names.
        Rule,
        /// An event that a leaf writes.
        Event,
        /// A setting that a start reads.
        Setting,
        /// A word of the language.
        Word,
    }

    /// What the census finds of a name.
    #[derive(Debug, PartialEq, Eq)]
    enum Fault {
        /// The name of one of the six kinds is refused.
        Refused(String),
        /// It is answered with no sense of one of its kinds, or, of a path, without its leaf.
        Unkinded(String),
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

    /// Returns each name of the six kinds over `tree` and `pages`, once, with its kinds, from the source that states each kind: the tree's paths and the events that its leaves write, the program's reasons and the API's, the rules, the settings that a start reads, and the words that the reader gives of `pages`.
    fn stated(tree: &Tree, pages: &[(&str, &str)]) -> Vec<(String, Vec<Kind>)> {
        let mut named: Vec<(String, Kind)> = Vec::new();
        for leaf in tree.leaves() {
            named.push((leaf.leaf().path.clone(), Kind::Leaf));
            match &leaf.leaf().lasting {
                Lasting::Stays { events } => {
                    named.extend(
                        events
                            .iter()
                            .map(|event| (event.name().to_owned(), Kind::Event)),
                    );
                }
                Lasting::Finishes {
                    result: _,
                    timeout_seconds: _,
                } => {}
            }
        }
        let reasons = (ProgramReason::ALL.iter().map(|reason| reason.name()))
            .chain(Reason::ALL.iter().map(|reason| reason.name()));
        named.extend(reasons.map(|name| (name.to_owned(), Kind::Reason)));
        named.extend((Rule::ALL.iter()).map(|rule| (rule.name().to_owned(), Kind::Rule)));
        named.extend(settings::names().map(|name| (name.to_owned(), Kind::Setting)));
        let read = Names::new(
            tree,
            Lists {
                pages,
                ..Lists::default()
            },
        );
        for (name, sense) in read.each() {
            match sense {
                Sense::Word(_) => named.push((name.to_owned(), Kind::Word)),
                Sense::Reason(_) | Sense::Rule(_) | Sense::Event(_) | Sense::Setting(_) => {}
            }
        }
        let mut stated: Vec<(String, Vec<Kind>)> = Vec::new();
        for (name, kind) in named {
            match stated.iter_mut().find(|(earlier, _)| *earlier == name) {
                Some((_, kinds)) if !kinds.contains(&kind) => kinds.push(kind),
                Some(_) => {}
                None => stated.push((name, vec![kind])),
            }
        }
        stated
    }

    /// Returns whether `found` holds `kind`: a leaf, where it is a path's kind, and otherwise a sense of that kind.
    fn holds(found: &Described, kind: Kind) -> bool {
        let senses = match found {
            Described::Leaf { leaf: _, senses } => senses.as_ref(),
            Described::Senses { senses } => Some(senses),
            Described::Program { program: _ } => None,
        };
        let of_kind = |sense: &Sense| match sense {
            Sense::Reason(_) => kind == Kind::Reason,
            Sense::Rule(_) => kind == Kind::Rule,
            Sense::Event(_) => kind == Kind::Event,
            Sense::Setting(_) => kind == Kind::Setting,
            Sense::Word(_) => kind == Kind::Word,
        };
        match kind {
            Kind::Leaf => matches!(found, Described::Leaf { leaf: _, senses: _ }),
            Kind::Reason | Kind::Rule | Kind::Event | Kind::Setting | Kind::Word => {
                senses.is_some_and(|senses| senses.senses().iter().any(of_kind))
            }
        }
    }

    /// Returns what the census row **names are described** finds of `describe` over `names`: every name that `stated` gives answered, with a leaf or a sense of each of its kinds and exactly the leaf and the senses that `names` hold of it, in a line within its bound, and each of [`NOT_NAMES`] refused as `unknown_leaf`.
    fn undescribed(
        names: &Names<'_>,
        stated: &[(String, Vec<Kind>)],
        describe: impl Fn(&Names<'_>, Option<&str>) -> Result<Described, Misread>,
    ) -> Vec<Fault> {
        let mut faults = Vec::new();
        for (name, kinds) in stated {
            let name = name.as_str();
            let Ok(found) = describe(names, Some(name)) else {
                faults.push(Fault::Refused(name.to_owned()));
                continue;
            };
            if !kinds.iter().all(|kind| holds(&found, *kind)) {
                faults.push(Fault::Unkinded(name.to_owned()));
            }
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

    /// Every name of the six kinds, as the source of each kind states it, is answered with its kinds and exactly its leaf and its senses, in a line within its bound, and words that name nothing are refused.
    ///
    /// Scenario: the census row **names are described** judges the program's `describe` over its tree, its lists and its pages.
    ///
    /// Expected behavior:
    /// - it finds nothing.
    #[test]
    fn names_are_described() {
        let tree = tree().unwrap();
        let stated = stated(&tree, &PAGES);
        assert_eq!(undescribed(&names(&tree, &PAGES), &stated, described), []);
    }

    /// The census finds each wrong planted in `describe` or in a page, and that wrong alone.
    ///
    /// Scenario: the census judges a `describe` that drops the last sense of `check`, which it answers beside the leaf; one that answers `usage` with `check`'s senses; one that refuses `space`; and the program's `describe` over the pages and one planted with a row of 9,000 bytes, of the word `long`.
    ///
    /// Expected behavior:
    /// - it finds `check` unlike its senses, `usage` answered, `space` refused, and `long` past the bound, each alone.
    #[test]
    fn the_census_finds_each_planted_wrong() {
        let tree = tree().unwrap();
        let names = names(&tree, &PAGES);
        let stated = stated(&tree, &PAGES);
        let check = |names: &Names<'_>| match described(names, Some("check")) {
            Ok(Described::Leaf {
                leaf,
                senses: Some(senses),
            }) => (leaf, senses),
            other => panic!("{other:?}"),
        };
        let drops = |names: &Names<'_>, name: Option<&str>| match name {
            Some("check") => {
                let (leaf, senses) = check(names);
                let mut senses = senses.senses().to_vec();
                senses.pop();
                let senses = Senses::new(senses);
                Ok(Described::Leaf { leaf, senses })
            }
            _ => described(names, name),
        };
        let usage = |names: &Names<'_>, name: Option<&str>| match name {
            Some("usage") => Ok(Described::Senses {
                senses: check(names).1,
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
            undescribed(&names, &stated, drops),
            [Fault::Unlike("check".to_owned())]
        );
        assert_eq!(
            undescribed(&names, &stated, usage),
            [Fault::Answered("usage".to_owned())]
        );
        assert_eq!(
            undescribed(&names, &stated, space),
            [Fault::Refused("space".to_owned())]
        );
        assert_eq!(
            undescribed(
                &super::names(&tree, &planted),
                &self::stated(&tree, &planted),
                described
            ),
            [Fault::PastBound("long".to_owned())]
        );
    }

    /// The census finds a kind left out of the names that `describe` reads, since it asks each name from the source of its kind.
    ///
    /// Scenario: the census judges the program's `describe` over names made with no rules, then over names made with no settings.
    ///
    /// Expected behavior:
    /// - over the names with no rules, it finds `not_json` refused, and each fault that it finds is of a rule's name;
    /// - over the names with no settings, it finds `mode`, a word too, answered with no sense of a setting.
    #[test]
    fn the_census_finds_a_kind_left_out_of_the_names() {
        let tree = tree().unwrap();
        let stated = stated(&tree, &PAGES);
        let no_rules = Names::new(
            &tree,
            Lists {
                rules: Vec::new(),
                ..lists(&PAGES)
            },
        );
        let faults = undescribed(&no_rules, &stated, described);
        assert!(
            faults.contains(&Fault::Refused("not_json".to_owned())),
            "{faults:?}"
        );
        for fault in &faults {
            let (Fault::Refused(name) | Fault::Unkinded(name)) = fault else {
                panic!("{fault:?}");
            };
            assert!(Rule::named(name).is_some(), "{fault:?}");
        }
        let no_settings = Names::new(
            &tree,
            Lists {
                settings: Vec::new(),
                ..lists(&PAGES)
            },
        );
        let faults = undescribed(&no_settings, &stated, described);
        assert!(
            faults.contains(&Fault::Unkinded("mode".to_owned())),
            "{faults:?}"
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

    /// The pages that the program holds are every page of the specification's folder.
    ///
    /// Scenario: the files of `docs/spec` whose names end in `.md` are listed, and so are the program's pages.
    ///
    /// Expected behavior:
    /// - the two lists are the same, byte by byte, in the order of their names.
    #[test]
    fn the_pages_are_every_file_of_the_specification() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../docs/spec");
        let mut files: Vec<String> = (std::fs::read_dir(folder).unwrap())
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|file| {
                std::path::Path::new(file)
                    .extension()
                    .is_some_and(|extension| extension == "md")
            })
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
