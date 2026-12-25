// SPDX-License-Identifier: Apache-2.0
//! The program's tree: `serve` and `migrate`, of whoever runs a server, then `describe`, of the program about itself, in the groups and the order of command line §8, each with its description (command line §7).
//!
//! `serve` and `migrate` take [`CONFIG`] and each option of the settings' table ([`settings::options`]), each with one value, which their templates write in that order: the settings judge a value, so each is passed on as it is written. `describe` takes the words of a name.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use cli_runtime::{NotATree, Tree};
use output::{
    Asks, Described, Effect, EventName, Lasting, Leaf as Fields, LeafDescription, LeafError,
    Migrated, NotALeaf, PROGRAM, ProgramReason, ResultSchema,
};
use serde_json::{Map, Value, json};

/// The option that names the file of the server's settings.
pub(crate) const CONFIG: &str = "--config";

/// How long `describe` may take, in whole seconds: it reads what the program holds.
const DESCRIBING: NonZeroU32 = match NonZeroU32::new(10) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// How long `migrate` may take, in whole seconds: it waits for another's hold on the store for up to [`store::BUSY`], then makes its moves.
const MIGRATING: NonZeroU32 = match NonZeroU32::new(300) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// A leaf of the program's tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leaf {
    /// `serve`, which starts a server.
    Serve,
    /// `migrate`, which moves the store forward.
    Migrate,
    /// `describe`, which says what the program is, or what a leaf is.
    Describe,
}

impl Leaf {
    /// Every leaf, in the order of the tree.
    const ALL: [Self; 3] = [Self::Serve, Self::Migrate, Self::Describe];

    /// Returns the leaf's path.
    pub(crate) const fn path(self) -> &'static str {
        match self {
            Self::Serve => "serve",
            Self::Migrate => "migrate",
            Self::Describe => "describe",
        }
    }

    /// Returns the leaf whose path is `path`, where there is one.
    pub(crate) fn of(path: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|leaf| leaf.path() == path)
    }
}

/// Returns each option that `serve` and `migrate` take, each with a value: [`CONFIG`], then the settings' own.
pub(crate) fn options() -> impl Iterator<Item = &'static str> {
    std::iter::once(CONFIG).chain(settings::options())
}

/// Returns the member of a leaf's arguments that `option` gives: its name after `--`, with an underscore for each hyphen.
pub(crate) fn member(option: &str) -> String {
    option.trim_start_matches("--").replace('-', "_")
}

/// Why the program's leaves make no tree: a fault of the program, which it says and exits by.
#[derive(Debug)]
pub(crate) enum Untreed {
    /// A leaf's description is not what command line §7 asks of it.
    Leaf(NotALeaf),
    /// The leaves, in their groups, are not a tree.
    Tree(NotATree),
}

impl std::fmt::Display for Untreed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Leaf(fault) => fault.fmt(formatter),
            Self::Tree(fault) => fault.fmt(formatter),
        }
    }
}

impl From<NotALeaf> for Untreed {
    fn from(fault: NotALeaf) -> Self {
        Self::Leaf(fault)
    }
}

impl From<NotATree> for Untreed {
    fn from(fault: NotATree) -> Self {
        Self::Tree(fault)
    }
}

/// Returns the program's tree.
///
/// # Errors
///
/// [`Untreed`] where a leaf's description is not what command line §7 asks of it, or the leaves make no tree.
pub(crate) fn tree() -> Result<Tree, Untreed> {
    let serve = LeafDescription::new(serving(
        Leaf::Serve,
        "Start a server: read its settings, take its store, and serve over HTTP until a signal stops it.",
        Lasting::Stays {
            events: BTreeSet::from([EventName::Ready, EventName::Heartbeat, EventName::End]),
        },
        Some(ProgramReason::ListenRefused),
    ))?;
    let migrate = LeafDescription::new(serving(
        Leaf::Migrate,
        "Move the store that the settings name forward by the program's moves, making it where it is missing.",
        Lasting::Finishes {
            result: ResultSchema::of::<Migrated>(),
            timeout_seconds: MIGRATING,
        },
        None,
    ))?;
    let describe = LeafDescription::new(describing())?;
    Ok(Tree::new(vec![vec![serve, migrate], vec![describe]], &[])?)
}

/// Returns what the description of `leaf`, `serve` or `migrate`, is made from: what it does, how it lasts, and the reason that it meets beside those of the settings and the store, where it meets one.
fn serving(leaf: Leaf, description: &str, lasting: Lasting, more: Option<ProgramReason>) -> Fields {
    let path = leaf.path();
    let written = options()
        .map(|option| {
            let value = if option == CONFIG {
                "file".to_owned()
            } else {
                member(option)
            };
            format!(" [{option} <{value}>]")
        })
        .collect::<Vec<String>>()
        .concat();
    let properties: Map<String, Value> = options()
        .map(|option| (member(option), json!({"type": "string"})))
        .collect();
    let parameters =
        json!({"type": "object", "properties": properties, "additionalProperties": false});
    let example = match leaf {
        Leaf::Migrate => format!("{PROGRAM} {path} {CONFIG} settings.toml"),
        Leaf::Serve | Leaf::Describe => format!("{PROGRAM} {path}"),
    };
    let errors = [
        ProgramReason::UnknownOption,
        ProgramReason::InvalidArgument,
        ProgramReason::SettingsRefused,
        ProgramReason::NoFile,
        ProgramReason::ReadRefused,
        ProgramReason::FileUnreadable,
        ProgramReason::StoreRefused,
        ProgramReason::StoreUnreachable,
    ];
    Fields {
        path: path.to_owned(),
        description: description.to_owned(),
        template: format!("{PROGRAM} {path}{written}"),
        parameters: parameters.as_object().cloned().unwrap_or_default(),
        examples: vec![example],
        effect: Effect::Write,
        untrusted: false,
        asks: Asks::NoServer,
        lasting,
        errors: errors
            .into_iter()
            .chain(more)
            .map(LeafError::Program)
            .collect(),
    }
}

/// Returns what the description of `describe` is made from.
fn describing() -> Fields {
    let parameters = json!({
        "type": "object",
        "properties": {"name": {"type": "string"}},
        "additionalProperties": false,
    });
    let errors = [
        ProgramReason::UnknownOption,
        ProgramReason::InvalidArgument,
        ProgramReason::UnknownLeaf,
    ];
    Fields {
        path: Leaf::Describe.path().to_owned(),
        description: "Describe the program, or the leaf whose path is given.".to_owned(),
        template: format!("{PROGRAM} describe [<name>...]"),
        parameters: parameters.as_object().cloned().unwrap_or_default(),
        examples: vec![
            format!("{PROGRAM} describe"),
            format!("{PROGRAM} describe serve"),
        ],
        effect: Effect::Read,
        untrusted: false,
        asks: Asks::NoServer,
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<Described>(),
            timeout_seconds: DESCRIBING,
        },
        errors: errors.into_iter().map(LeafError::Program).collect(),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use cli_runtime::{Asked, read};
    use serde_json::{Map, Value};

    use super::{Leaf, member, options, tree};

    /// Returns what the words of `line` ask of the program's tree: the path of the leaf and its arguments, or the reason that refuses them, with its details.
    fn asked(line: &str) -> Result<(String, Map<String, Value>), (String, Value)> {
        let tree = tree().unwrap();
        let words: Vec<OsString> = line.split_whitespace().map(OsString::from).collect();
        let refused = |misread: &cli_runtime::Misread| {
            let refusal = misread.refusal();
            let details = Value::Object(refusal.details());
            (refusal.reason().name().to_owned(), details)
        };
        match read(&tree, &words) {
            Ok(invocation) => match invocation.asked() {
                Asked::Run {
                    leaf,
                    args: Ok(args),
                } => Ok((leaf.leaf().path.clone(), args.clone())),
                Asked::Run {
                    leaf: _,
                    args: Err(misread),
                }
                | Asked::Refused(misread) => Err(refused(misread)),
                other @ (Asked::Help(_) | Asked::Listing(_) | Asked::Version) => {
                    panic!("{line} asks for no leaf: {other:?}")
                }
            },
            Err(misread) => Err(refused(&misread)),
        }
    }

    /// `serve` and `migrate` take `--config` and each option of the settings' table, each with its value, and refuse an option that the table lacks; their templates name each.
    ///
    /// Scenario: `serve` and `migrate` are each given each option that they take, with a value; then `--store`, which the table names no option of; and the two templates are read from the tree.
    ///
    /// Expected behavior:
    /// - each option is taken by each, with its value under the option's member;
    /// - `--store` is refused by each as `unknown_option`;
    /// - each template is the leaf's path with `[--config <file>] [--mode <mode>] [--listen <listen>]`.
    #[test]
    fn serve_takes_the_options_of_the_settings_table() {
        for path in [Leaf::Serve.path(), Leaf::Migrate.path()] {
            for option in options() {
                let args = Map::from_iter([(member(option), Value::from("x"))]);
                assert_eq!(
                    asked(&format!("{path} {option} x")),
                    Ok((path.to_owned(), args)),
                    "{path} {option}"
                );
            }
            let (reason, details) = asked(&format!("{path} --store memory")).unwrap_err();
            assert_eq!(
                (reason.as_str(), &details["option"]),
                ("unknown_option", &Value::from("--store"))
            );
            let tree = tree().unwrap();
            assert_eq!(
                tree.leaf(path).unwrap().leaf().template,
                format!("kinegraph {path} [--config <file>] [--mode <mode>] [--listen <listen>]")
            );
        }
    }

    /// Each leaf of the program's tree is one that the program runs, by its path, in the order of command line §8.
    ///
    /// Scenario: the program's tree is made, and each of its leaves is looked up by its path.
    ///
    /// Expected behavior:
    /// - it is made, and holds `serve`, `migrate` and `describe`, in that order;
    /// - each path is that of a leaf that the program runs.
    #[test]
    fn each_leaf_of_the_tree_is_one_that_the_program_runs() {
        let tree = tree().unwrap();

        let paths: Vec<&str> = (tree.leaves().iter())
            .map(|leaf| leaf.leaf().path.as_str())
            .collect();

        assert_eq!(paths, ["serve", "migrate", "describe"]);
        for path in paths {
            assert_eq!(Leaf::of(path).map(Leaf::path), Some(path));
        }
    }
}
