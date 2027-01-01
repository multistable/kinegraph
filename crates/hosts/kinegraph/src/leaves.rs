// SPDX-License-Identifier: Apache-2.0
//! The program's tree: `init`, `convert`, `check`, `test`, `dev`, `kinds lock`, `kinds list` and `kinds show`, of an author in a folder, which `cli_init`, `cli_convert`, `cli_graphs`, `cli_rehearsals` and `cli_dev` describe and `cli_init`, `cli_convert`, `cli_graphs`, `cli_rehearsals` and the program run, the last three under the first word `kinds` and its sentence; `runs start`, `runs read`, `runs wait` and `runs message`, of a reader or an operator of a space, which `cli_runs` describes and runs, under the first word `runs` and its sentence, and `releases plan`, `releases deploy` and `releases deployment`, which `cli_releases` describes and runs, under `releases`; `serve` and `migrate`, of whoever runs a server; then `describe`, of the program about itself, in the groups and the order of command line §8, each with its description (command line §7).
//!
//! `serve`, `migrate` and `dev` take [`CONFIG`] and each option of the settings' table ([`settings::options`]), each with one value, which their templates write in that order: the settings judge a value, so each is passed on as it is written; `dev` judges its folder by its form. `describe` takes the words of a name, of the six kinds of command line §7.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use cli_runtime::{DESCRIBE, NotATree, Tree, member_of};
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

/// How long `migrate` may take, in whole seconds, as its description says: it waits for another's hold on a `sqlite` store for up to [`store::BUSY`], and on a `postgres` one for as long as another's moves of it take, then makes its moves. Nothing of the program ends it past that time.
const MIGRATING: NonZeroU32 = match NonZeroU32::new(300) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the value of the argument of `member` of `leaf`, a leaf of the program's tree, that `value` gives, judged by its form as the reader reads its word: by `runs`, the forms of the leaves of runs over the invocation's words, for a leaf of runs; by its own, for `init`, for `convert`, for a leaf of graphs, of rehearsals, of releases and `dev`; and as it is written for any other, whose leaf judges it.
///
/// # Errors
///
/// What the value is to be, where it is not of its form.
pub(crate) fn form(
    runs: &mut cli_runs::Forms,
    leaf: &LeafDescription,
    member: &str,
    value: &str,
) -> Result<Value, cli_runtime::Expected> {
    match Leaf::of(&leaf.leaf().path) {
        Some(Leaf::Runs(leaf)) => runs.judged(leaf, member, value),
        Some(Leaf::Graphs(leaf)) => leaf.judged(member, value),
        Some(Leaf::Rehearsals(leaf)) => leaf.judged(member, value),
        Some(Leaf::Releases(leaf)) => leaf.judged(member, value),
        Some(Leaf::Init) => cli_init::judged(member, value),
        Some(Leaf::Convert) => cli_convert::judged(member, value),
        Some(Leaf::Dev) => cli_dev::form(member, value),
        Some(Leaf::Serve | Leaf::Migrate | Leaf::Describe) | None => {
            Ok(Value::String(value.to_owned()))
        }
    }
}

/// A leaf of the program's tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leaf {
    /// `init`, which writes a new project.
    Init,
    /// `convert`, which writes the file of this format that one of the old format becomes.
    Convert,
    /// A leaf of graphs, which works on files where they are.
    Graphs(cli_graphs::Leaf),
    /// A leaf of rehearsals, which works on files where they are.
    Rehearsals(cli_rehearsals::Leaf),
    /// `dev`, which serves a project as its author works on it.
    Dev,
    /// A leaf of runs, which asks a server.
    Runs(cli_runs::Leaf),
    /// A leaf of releases, which asks a server.
    Releases(cli_releases::Leaf),
    /// `serve`, which starts a server.
    Serve,
    /// `migrate`, which moves the store forward.
    Migrate,
    /// `describe`, which says what the program is, or what a name means.
    Describe,
}

impl Leaf {
    /// Every leaf, in the order of the tree.
    const ALL: [Self; 18] = [
        Self::Init,
        Self::Convert,
        Self::Graphs(cli_graphs::Leaf::Check),
        Self::Rehearsals(cli_rehearsals::Leaf::Test),
        Self::Dev,
        Self::Graphs(cli_graphs::Leaf::KindsLock),
        Self::Graphs(cli_graphs::Leaf::KindsList),
        Self::Graphs(cli_graphs::Leaf::KindsShow),
        Self::Runs(cli_runs::Leaf::Start),
        Self::Runs(cli_runs::Leaf::Read),
        Self::Runs(cli_runs::Leaf::Wait),
        Self::Runs(cli_runs::Leaf::Message),
        Self::Releases(cli_releases::Leaf::Plan),
        Self::Releases(cli_releases::Leaf::Deploy),
        Self::Releases(cli_releases::Leaf::Deployment),
        Self::Serve,
        Self::Migrate,
        Self::Describe,
    ];

    /// Returns the leaf's path.
    pub(crate) const fn path(self) -> &'static str {
        match self {
            Self::Init => cli_init::PATH,
            Self::Convert => cli_convert::PATH,
            Self::Graphs(leaf) => leaf.path(),
            Self::Rehearsals(leaf) => leaf.path(),
            Self::Dev => cli_dev::PATH,
            Self::Runs(leaf) => leaf.path(),
            Self::Releases(leaf) => leaf.path(),
            Self::Serve => "serve",
            Self::Migrate => "migrate",
            Self::Describe => DESCRIBE,
        }
    }

    /// Returns the leaf whose path is `path`, where there is one.
    pub(crate) fn of(path: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|leaf| leaf.path() == path)
    }
}

/// Returns each option that `serve`, `migrate` and `dev` take, each with a value: [`CONFIG`], then the settings' own.
pub(crate) fn options() -> impl Iterator<Item = &'static str> {
    std::iter::once(CONFIG).chain(settings::options())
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
        &[ProgramReason::ListenRefused, ProgramReason::RunnerRefused],
    ))?;
    let migrate = LeafDescription::new(serving(
        Leaf::Migrate,
        "Move the store that the settings name forward by the program's moves, making it where it is missing.",
        Lasting::Finishes {
            result: ResultSchema::of::<Migrated>(),
            timeout_seconds: MIGRATING,
        },
        &[],
    ))?;
    let describe = LeafDescription::new(describing())?;
    let options: Vec<&str> = options().collect();
    let author = (Leaf::ALL.into_iter())
        .filter_map(|leaf| match leaf {
            Leaf::Init => Some(cli_init::description()),
            Leaf::Convert => Some(cli_convert::description()),
            Leaf::Graphs(leaf) => Some(leaf.description()),
            Leaf::Rehearsals(leaf) => Some(leaf.description()),
            Leaf::Dev => Some(LeafDescription::new(cli_dev::described(&options))),
            Leaf::Runs(_) | Leaf::Releases(_) | Leaf::Serve | Leaf::Migrate | Leaf::Describe => {
                None
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let releases = cli_releases::Leaf::ALL.map(cli_releases::Leaf::description);
    let space = (cli_runs::Leaf::ALL.into_iter())
        .map(cli_runs::Leaf::description)
        .chain(releases)
        .collect::<Result<Vec<_>, _>>()?;
    let groups = vec![author, space, vec![serve, migrate], vec![describe]];
    Ok(Tree::new(
        groups,
        &[
            cli_graphs::FIRST_WORD,
            cli_runs::FIRST_WORD,
            cli_releases::FIRST_WORD,
        ],
    )?)
}

/// Returns what the description of `leaf`, `serve` or `migrate`, is made from: what it does, how it lasts, and the reasons that it meets beside those of the settings and the store.
fn serving(leaf: Leaf, description: &str, lasting: Lasting, more: &[ProgramReason]) -> Fields {
    let path = leaf.path();
    let written = options()
        .map(|option| {
            let value = if option == CONFIG {
                "file".to_owned()
            } else {
                member_of(option)
            };
            format!(" [{option} <{value}>]")
        })
        .collect::<Vec<String>>()
        .concat();
    let properties: Map<String, Value> = options()
        .map(|option| (member_of(option), json!({"type": "string"})))
        .collect();
    let parameters =
        json!({"type": "object", "properties": properties, "additionalProperties": false});
    let example = match leaf {
        Leaf::Migrate => format!("{PROGRAM} {path} {CONFIG} settings.toml"),
        Leaf::Init
        | Leaf::Convert
        | Leaf::Graphs(_)
        | Leaf::Rehearsals(_)
        | Leaf::Dev
        | Leaf::Runs(_)
        | Leaf::Releases(_)
        | Leaf::Serve
        | Leaf::Describe => {
            format!("{PROGRAM} {path}")
        }
    };
    let errors = [
        ProgramReason::UnknownOption,
        ProgramReason::InvalidVariable,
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
            .chain(more.iter().copied())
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
        ProgramReason::InvalidVariable,
        ProgramReason::InvalidArgument,
        ProgramReason::UnknownLeaf,
    ];
    Fields {
        path: Leaf::Describe.path().to_owned(),
        description: "Describe the program, or what a name means: its leaf and its senses."
            .to_owned(),
        template: format!("{PROGRAM} {DESCRIBE} [<name>...]"),
        parameters: parameters.as_object().cloned().unwrap_or_default(),
        examples: vec![
            format!("{PROGRAM} {DESCRIBE}"),
            format!("{PROGRAM} {DESCRIBE} serve"),
            format!("{PROGRAM} {DESCRIBE} not_found"),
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

    use cli_runtime::{Asked, member_of, read};
    use serde_json::{Map, Value};

    use super::{Leaf, options, tree};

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
                let args = Map::from_iter([(member_of(option), Value::from("x"))]);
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
    /// - it is made, and holds `init`, `convert`, `check`, `test`, `dev`, `kinds lock`, `kinds list`, `kinds show`, `runs start`, `runs read`, `runs wait`, `runs message`, `releases plan`, `releases deploy`, `releases deployment`, `serve`, `migrate` and `describe`, in that order;
    /// - each path is that of a leaf that the program runs.
    #[test]
    fn each_leaf_of_the_tree_is_one_that_the_program_runs() {
        let tree = tree().unwrap();

        let paths: Vec<&str> = (tree.leaves().iter())
            .map(|leaf| leaf.leaf().path.as_str())
            .collect();

        assert_eq!(
            paths,
            [
                "init",
                "convert",
                "check",
                "test",
                "dev",
                "kinds lock",
                "kinds list",
                "kinds show",
                "runs start",
                "runs read",
                "runs wait",
                "runs message",
                "releases plan",
                "releases deploy",
                "releases deployment",
                "serve",
                "migrate",
                "describe"
            ]
        );
        for path in paths {
            assert_eq!(Leaf::of(path).map(Leaf::path), Some(path));
        }
    }
}
