// SPDX-License-Identifier: Apache-2.0
//! The reader of an invocation's words: what the words after the program's name ask for, read against the tree as command line §5 says, or why they are refused.
//!
//! A word that opens with `--` is an option, and every other word is positional. The longest path of the tree that the first positional words spell names the leaf, and no search is longer than the tree's longest path. Before the path, and where no leaf is named, only `--human`, `--help`, `--verbose` and `--version` may stand, each a switch. After it, the words are the leaf's own: its options, by [`parameters`](crate::parameters)' rule, and its positional arguments in the order of its template, with `--human`, `--help` and `--verbose`, which every leaf takes. Positional words that, all of them, spell the first words of paths and no leaf ask for the listing of the leaves under them, and none for the listing of the first words.
//!
//! The words are refused for the first of these that holds: `invalid_word`, `unknown_leaf`, `unknown_option`. Then `--help` is answered, and nothing more is judged; then a leaf's arguments are judged, as `invalid_argument`, in the order of the words. A value is passed on as it is written, and its leaf judges it.

use std::ffi::OsString;
use std::num::NonZeroU32;

use output::{
    InvalidArgument, InvalidWord, LeafDescription, Line, NextAction, ProgramRefusal, Refused, Said,
    UnknownLeaf, UnknownOption, Unmade,
};
use serde_json::{Map, Value};

use crate::Tree;
use crate::cut::cut;
use crate::nearest::{Candidate, closest, nearest};
use crate::parameters::{Takes, options, positionals, required, word_of};

/// The program's name, which opens every invocation that a line names.
pub const PROGRAM: &str = "kinegraph";

/// The switch that asks for a rendering in place of the line (command line §9).
const HUMAN: &str = "--human";
/// The switch that asks what `describe` answers in place of running a leaf (command line §7).
const HELP: &str = "--help";
/// The switch that writes the log at `debug` (command line §1).
const VERBOSE: &str = "--verbose";
/// The switch that asks for the program's version (command line §5).
const VERSION: &str = "--version";

/// What the words ask for, with the switches that every leaf and the listing take.
#[derive(Clone, Debug, PartialEq)]
pub struct Invocation<'t> {
    /// What the words ask for.
    asked: Asked<'t>,
    /// The switches given.
    switches: Switches,
}

/// What the words ask for.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked<'t> {
    /// A leaf to run, with the arguments that its words give it by name, or the refusal of them.
    Run {
        /// The leaf that the words name.
        leaf: &'t LeafDescription,
        /// The arguments, or `invalid_argument`, which is judged after `--help` and after the variables.
        args: Result<Map<String, Value>, Misread>,
    },
    /// What `describe` answers of these words, in place of what they ask: of a leaf's path, of the first words of paths, or, where there is none, of the program.
    Help(Vec<String>),
    /// The listing of the leaves whose paths open with these words, or, where there is none, of the first words.
    Listing(Vec<String>),
    /// The program's version.
    Version,
}

/// Why the words are refused, with what the line of the refusal says beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Misread {
    /// The program's name and the leaf's path, or the words that were read as a path.
    command: String,
    /// The refusal.
    refusal: ProgramRefusal,
    /// What may follow, made from the tree alone.
    next_actions: Vec<NextAction>,
}

/// The switches that every leaf and the listing take, each given or not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Switches {
    /// `--human`.
    human: bool,
    /// `--help`.
    help: bool,
    /// `--verbose`.
    verbose: bool,
}

impl<'t> Invocation<'t> {
    /// Returns what the words ask for.
    #[must_use]
    pub const fn asked(&self) -> &Asked<'t> {
        &self.asked
    }

    /// Returns whether `--human` is given.
    #[must_use]
    pub const fn human(&self) -> bool {
        self.switches.human
    }

    /// Returns whether `--verbose` is given.
    #[must_use]
    pub const fn verbose(&self) -> bool {
        self.switches.verbose
    }
}

impl Misread {
    /// Returns the line's `command`: the program's name and the leaf's path, or the words that were read as a path.
    #[must_use]
    pub fn command(&self) -> &str {
        &self.command
    }

    /// Returns the refusal.
    #[must_use]
    pub const fn refusal(&self) -> &ProgramRefusal {
        &self.refusal
    }

    /// Returns the next actions, the most useful first.
    #[must_use]
    pub fn next_actions(&self) -> &[NextAction] {
        &self.next_actions
    }

    /// Returns the line of the refusal.
    ///
    /// # Errors
    ///
    /// [`Unmade`] where the line is not made, which a refusal of the reader's never is: its next actions end with one that describes.
    pub fn line(&self) -> Result<Line, Unmade> {
        let said = Said::Refusal(Refused::from(&self.refusal));
        Line::new(self.command.clone(), said, self.next_actions.clone())
    }
}

impl Switches {
    /// Returns the switches with the one that `word` names given, or none where `word` is none of the three.
    fn with(self, word: &str) -> Option<Self> {
        match word {
            HUMAN => Some(Self {
                human: true,
                ..self
            }),
            HELP => Some(Self { help: true, ..self }),
            VERBOSE => Some(Self {
                verbose: true,
                ..self
            }),
            _ => None,
        }
    }
}

/// Returns what `words`, those after the program's name, ask of `tree`.
///
/// # Errors
///
/// [`Misread`], with `invalid_word`, `unknown_leaf` or `unknown_option`, the first that holds.
pub fn read<'t>(tree: &'t Tree, words: &[OsString]) -> Result<Invocation<'t>, Misread> {
    let words = texts(words)?;
    match named(tree, &words) {
        Some((leaf, end)) => of_leaf(leaf, &words, end),
        None => of_none(tree, &words),
    }
}

/// Returns `words` as text, or `invalid_word` for the first that is not.
fn texts(words: &[OsString]) -> Result<Vec<&str>, Misread> {
    let refused = |at: usize| {
        let index = u32::try_from(at + 1).ok().and_then(NonZeroU32::new);
        let index = index.unwrap_or(NonZeroU32::MAX);
        let refusal = ProgramRefusal::InvalidWord(InvalidWord { index });
        refused(PROGRAM.to_owned(), refusal, Vec::new())
    };
    (words.iter().enumerate())
        .map(|(at, word)| word.to_str().ok_or_else(|| refused(at)))
        .collect()
}

/// Returns whether `word` is an option.
fn is_option(word: &str) -> bool {
    word.starts_with("--")
}

/// Returns an option's name, the part of `word` before `=`, and its value after `=`, where it holds one.
fn split(word: &str) -> (&str, Option<&str>) {
    word.split_once('=')
        .map_or((word, None), |(name, value)| (name, Some(value)))
}

/// Returns the leaf whose path is the longest that the first positional words of `words` spell, with the place among `words` of the path's last word.
fn named<'t>(tree: &'t Tree, words: &[&str]) -> Option<(&'t LeafDescription, usize)> {
    let positional: Vec<(usize, &str)> = (words.iter().copied().enumerate())
        .filter(|(_, word)| !is_option(word))
        .collect();
    (1..=positional.len().min(tree.longest()))
        .rev()
        .find_map(|count| {
            let taken = positional.get(..count)?;
            let path: Vec<&str> = taken.iter().map(|(_, word)| *word).collect();
            let (end, _) = taken.last()?;
            tree.leaf(&path.join(" ")).map(|leaf| (leaf, *end))
        })
}

/// Reads `words`, which name no leaf: the listing, the program's description or its version, or a refusal.
fn of_none<'t>(tree: &'t Tree, words: &[&str]) -> Result<Invocation<'t>, Misread> {
    let given: Vec<&str> = words
        .iter()
        .copied()
        .filter(|word| !is_option(word))
        .collect();
    let command = cut(&[PROGRAM]
        .iter()
        .chain(&given)
        .copied()
        .collect::<Vec<_>>()
        .join(" "));
    if !given.is_empty() && !tree.opens(&given) {
        return Err(unknown_leaf(tree, command, &given));
    }
    let (mut switches, mut version) = (Switches::default(), false);
    for word in words.iter().copied().filter(|word| is_option(word)) {
        match switches.with(word) {
            Some(with) => switches = with,
            None if word == VERSION => version = true,
            None => return Err(unknown_option(None, command, word)),
        }
    }
    if version && (switches.help || !given.is_empty()) {
        return Err(unknown_option(None, command, VERSION));
    }
    let given = given.into_iter().map(str::to_owned).collect();
    let asked = if switches.help {
        Asked::Help(given)
    } else if version {
        Asked::Version
    } else {
        Asked::Listing(given)
    };
    Ok(Invocation { asked, switches })
}

/// Reads `words`, whose word at `end` ends `leaf`'s path: `--help` of it, or a run with its arguments, or a refusal.
fn of_leaf<'t>(
    leaf: &'t LeafDescription,
    words: &[&str],
    end: usize,
) -> Result<Invocation<'t>, Misread> {
    let path = leaf.leaf().path.as_str();
    let command = format!("{PROGRAM} {path}");
    let mut switches = Switches::default();
    let before = words.get(..end).unwrap_or_default();
    for word in before.iter().copied().filter(|word| is_option(word)) {
        match switches.with(word) {
            Some(with) => switches = with,
            None => return Err(unknown_option(Some(leaf), command, word)),
        }
    }
    let after = words.get(end + 1..).unwrap_or_default();
    let (given, switches) = leaf_words(leaf, &command, after, switches)?;
    if switches.help {
        let path = path.split(' ').map(str::to_owned).collect();
        return Ok(Invocation {
            asked: Asked::Help(path),
            switches,
        });
    }
    let args = given.and_then(|(args, positional)| bound(leaf, args, &positional));
    Ok(Invocation {
        asked: Asked::Run { leaf, args },
        switches,
    })
}

/// A leaf's options by name, and its positional words, or the refusal of the first that does not fit.
type Given<'w> = Result<(Map<String, Value>, Vec<&'w str>), Misread>;

/// Reads `words`, those after `leaf`'s path: its options and its positional words, with the switches added to `switches`.
///
/// # Errors
///
/// `unknown_option`, for the first word that is no option of the leaf, wherever a word that does not fit stands before it.
fn leaf_words<'w>(
    leaf: &LeafDescription,
    command: &str,
    words: &[&'w str],
    mut switches: Switches,
) -> Result<(Given<'w>, Switches), Misread> {
    let options = options(leaf);
    let (mut args, mut positional, mut misfit) = (Map::new(), Vec::new(), None);
    let mut words = words.iter().copied();
    while let Some(word) = words.next() {
        if !is_option(word) {
            positional.push(word);
            continue;
        }
        let (name, inline) = split(word);
        let unfit = if let Some(with) = switches.with(name) {
            switches = with;
            inline.map(|_| (name, SWITCH))
        } else if let Some((_, option)) = options.iter().find(|(given, _)| given == name) {
            let value = match option.takes {
                Takes::Nothing => inline.map_or(Ok(Value::Bool(true)), |_| Err(SWITCH)),
                Takes::Value | Takes::List => (inline.or_else(|| words.next()))
                    .map(|value| Value::String(value.to_owned()))
                    .ok_or(VALUE),
            };
            match value.map(|value| add(&mut args, &option.member, option.takes, value)) {
                Ok(true) => None,
                Ok(false) => Some((name, ONCE)),
                Err(expected) => Some((name, expected)),
            }
        } else {
            return Err(unknown_option(Some(leaf), command.to_owned(), name));
        };
        if let Some((argument, expected)) = unfit {
            misfit.get_or_insert_with(|| invalid_argument(leaf, argument, expected));
        }
    }
    let given = misfit.map_or(Ok((args, positional)), Err);
    Ok((given, switches))
}

/// What an option that is given a value although it is a switch is to be.
const SWITCH: &str = "no value, since it is a switch";
/// What an option that is given no value is to be.
const VALUE: &str = "a value: the word after it, or what follows `=`";
/// What an option that takes one value, and is given twice, is to be.
const ONCE: &str = "given once, since it takes one value";
/// What a positional word that the leaf takes no argument for is to be.
const NO_WORD: &str = "no word, since the leaf takes no positional argument more";
/// What an argument that the leaf needs is to be.
const NEEDED: &str = "given, since the leaf needs it";

/// Adds `value` to `args` as `member`, and returns whether it fits: an option that takes one value fits once.
fn add(args: &mut Map<String, Value>, member: &str, takes: Takes, value: Value) -> bool {
    match (takes, args.get_mut(member)) {
        (Takes::List, Some(Value::Array(values))) => values.push(value),
        (Takes::List, Some(_) | None) => {
            args.insert(member.to_owned(), Value::Array(vec![value]));
        }
        (Takes::Nothing | Takes::Value, Some(_)) => return false,
        (Takes::Nothing | Takes::Value, None) => {
            args.insert(member.to_owned(), value);
        }
    }
    true
}

/// Returns `args` with `positional` bound to `leaf`'s positional arguments, in the order of its template.
///
/// # Errors
///
/// `invalid_argument` for a positional word that the leaf takes no argument for, then for an argument that the leaf needs and is not given.
fn bound(
    leaf: &LeafDescription,
    mut args: Map<String, Value>,
    positional: &[&str],
) -> Result<Map<String, Value>, Misread> {
    let arguments = positionals(leaf);
    let mut words = positional.iter().copied();
    for argument in &arguments {
        let value = if argument.rest {
            Some(words.by_ref().collect::<Vec<_>>().join(" ")).filter(|value| !value.is_empty())
        } else {
            words.next().map(str::to_owned)
        };
        if let Some(value) = value {
            args.insert(argument.member.clone(), Value::String(value));
        }
    }
    if let Some(word) = words.next() {
        return Err(invalid_argument(leaf, &cut(word), NO_WORD));
    }
    for member in required(leaf) {
        if !args.contains_key(member) {
            let positional = arguments.iter().any(|argument| argument.member == member);
            let argument = if positional {
                member.to_owned()
            } else {
                word_of(member)
            };
            return Err(invalid_argument(leaf, &argument, NEEDED));
        }
    }
    Ok(args)
}

/// Returns the refusal of `command` for `refusal`, its next actions `first` and then the one that describes the program.
fn refused(command: String, refusal: ProgramRefusal, first: Vec<NextAction>) -> Misread {
    let describe = NextAction {
        command: format!("{PROGRAM} describe"),
        description: "Describe the program: its version, and every leaf of its tree.".to_owned(),
    };
    let next_actions = first.into_iter().chain([describe]).collect();
    Misread {
        command,
        refusal,
        next_actions,
    }
}

/// Returns `unknown_leaf` of `given`, the positional words, which open with the path or first word nearest to them.
fn unknown_leaf(tree: &Tree, command: String, given: &[&str]) -> Misread {
    let words = cut(&given.join(" "));
    let nearest = nearest(tree, given).map(|candidate| match candidate {
        Candidate::Path(path) => NextAction {
            command: format!("{PROGRAM} describe {path}"),
            description: format!("Describe `{path}`, the leaf nearest to what was asked."),
        },
        Candidate::FirstWord(word) => NextAction {
            command: format!("{PROGRAM} {word}"),
            description: format!(
                "List the leaves under `{word}`, the first word nearest to what was asked."
            ),
        },
    });
    let refusal = ProgramRefusal::UnknownLeaf(UnknownLeaf { words });
    refused(command, refusal, nearest.into_iter().collect())
}

/// Returns `unknown_option` of `word`, with `leaf`'s options nearest to it where a leaf is named.
fn unknown_option(leaf: Option<&LeafDescription>, command: String, word: &str) -> Misread {
    let (option, _) = split(word);
    let closest = leaf.map(|leaf| {
        let mut words: Vec<String> = options(leaf).into_iter().map(|(word, _)| word).collect();
        words.extend([HUMAN, HELP, VERBOSE].map(str::to_owned));
        closest(option, &words)
    });
    let option = cut(option);
    let refusal = ProgramRefusal::UnknownOption(UnknownOption { option, closest });
    let first = leaf.map_or_default(of_the_leaf);
    refused(command, refusal, first)
}

/// Returns `invalid_argument` of `argument`, which is to be `expected`.
fn invalid_argument(leaf: &LeafDescription, argument: &str, expected: &str) -> Misread {
    let refusal = ProgramRefusal::InvalidArgument(InvalidArgument {
        argument: argument.to_owned(),
        expected: expected.to_owned(),
        valid: None,
    });
    let command = format!("{PROGRAM} {}", leaf.leaf().path);
    refused(command, refusal, of_the_leaf(leaf))
}

/// Returns the next actions that open the refusal of a leaf's words: its first example, then its description.
fn of_the_leaf(leaf: &LeafDescription) -> Vec<NextAction> {
    let path = &leaf.leaf().path;
    let example = leaf.leaf().examples.first().map(|example| NextAction {
        command: example.clone(),
        description: format!("Run the first example of `{path}`."),
    });
    let describe = NextAction {
        command: format!("{PROGRAM} describe {path}"),
        description: format!("Describe `{path}`: its arguments, its options and its examples."),
    };
    example.into_iter().chain([describe]).collect()
}
