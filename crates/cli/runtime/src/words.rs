// SPDX-License-Identifier: Apache-2.0
//! The reader of an invocation's words: what the words after the program's name ask for, read against the tree as command line §5 says, or why they are refused.
//!
//! Written again from `src/line/mod.rs` and `src/line/options.rs` of the crate `munus-cli` of <https://github.com/multistable/munus> at 5788f814411d9ab7c18b1f502f3bcaed481468a1, as `ORIGIN.md` says.
//!
//! A word that opens with `--` is an option, and every other word is positional. The longest path of the tree that the first positional words spell names the leaf, and no search is longer than the tree's longest path. Before the path, and where no leaf is named, only `--human`, `--help`, `--verbose` and `--version` may stand, each a switch. After it, the words are the leaf's own: its options, by [`parameters`](crate::parameters)' rule, and its positional arguments in the order of its template, with `--human`, `--help` and `--verbose`, which every leaf takes. An option that takes a value takes the next word only where that word does not open with `--`, so a value that does is given after `=`. Positional words that, all of them, spell the first words of paths and no leaf ask for the listing of the leaves under them, and none for the listing of the first words.
//!
//! The words are refused for the first of these that holds: `invalid_word`, `unknown_leaf`, `unknown_option`. Then `--help` is answered, and nothing more is judged; then a leaf's arguments are judged, as `invalid_argument`, in the order of the words: a switch given a value, wherever it stands, an option given no value, or a second where it takes one, an option that one given before it excludes, as the leaf's `parameters` say under `not`, and a positional word that the leaf takes no argument for; and where every word fits, the first argument that the leaf needs and was not given, in the order of `required` in its `parameters`. [`read_judged`] judges each value as its word is read, by the form that the caller gives for its leaf's member, so that a value that does not fit is refused in its place among the words, as `invalid_argument` with what the form says it is to be; what a word names and is read later, a file's content or standard input, is the leaf's to judge after the words. [`read`] judges no form, and passes each value on as it is written.

use std::borrow::Cow;
use std::ffi::OsString;

use output::{LeafDescription, PROGRAM};
use serde_json::{Map, Value};

use crate::Tree;
use crate::given::cut;
use crate::listing::command_of;
use crate::misread::{Misread, invalid_argument, invalid_word, unknown_leaf, unknown_option};
use crate::parameters::{
    Gives, Positional, Takes, excluding, options, positionals, required, word_of,
};

/// The switch that asks for a rendering in place of the line (command line §9).
pub(crate) const HUMAN: &str = "--human";
/// The switch that asks what `describe` answers in place of running a leaf (command line §7).
pub(crate) const HELP: &str = "--help";
/// The switch that writes the log at `debug` (command line §1).
pub(crate) const VERBOSE: &str = "--verbose";
/// The switch that asks for the program's version (command line §5).
const VERSION: &str = "--version";

/// An invocation as it was read: what its words ask for, its switches, and the options of its leaf that it gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Invocation<'t> {
    /// What the words ask for.
    asked: Asked<'t>,
    /// The switches given.
    switches: Switches,
    /// The members of the options of the leaf that its words give, each once, in the order that they are first given, whether or not each value fits.
    given: Vec<String>,
}

/// What the words ask for.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked<'t> {
    /// A leaf to run, with the arguments that its words give it by name, or the refusal of them.
    Run {
        /// The leaf that the words name.
        leaf: &'t LeafDescription,
        /// The arguments, each value whole, as the leaf runs with it, or `invalid_argument`, which is judged after `--help` and after the variables. A line that carries them cuts each value as command line §10 item 3 says, by [`carried`](crate::carried).
        args: Args,
    },
    /// What `describe` answers in place of what the words ask: of a leaf's path, or, where it holds no word, of the program.
    Help(Vec<String>),
    /// The listing of the leaves whose paths open with these words, or, where there is none, of the first words.
    Listing(Vec<String>),
    /// The program's version.
    Version,
    /// The refusal of words that name no leaf: `invalid_argument` of a switch given a value, which is judged after `--help` and after the variables.
    Refused(Misread),
}

/// A leaf's arguments by name, or the refusal of them.
type Args = Result<Map<String, Value>, Misread>;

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

    /// Returns whether the words give the option of the leaf whose member is `member`, whether or not its value fits, and with `--help` too: an option wins over its variable, so a caller that judges a variable before `--help` reads none whose option is given (command line §5, §6).
    #[must_use]
    pub fn gives(&self, member: &str) -> bool {
        self.given.iter().any(|given| given == member)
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

/// What judges the form of a leaf's value as its word is read: given the leaf, the member of its argument and the value as it is written, it returns the value as the leaf's arguments hold it, such as the number that a number's digits write, or what it is to be, which the refusal says.
pub type Forms<'f> = dyn FnMut(&LeafDescription, &str, &str) -> Result<Value, Expected> + 'f;

/// What a value that does not fit its form is to be, which its refusal, `invalid_argument`, says as `expected`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expected(pub String);

/// Returns what `words`, those after the program's name, ask of `tree`, each value as it is written.
///
/// # Errors
///
/// [`Misread`], with `invalid_word`, `unknown_leaf` or `unknown_option`, the first that holds.
pub fn read<'t>(tree: &'t Tree, words: &[OsString]) -> Result<Invocation<'t>, Misread> {
    read_judged(tree, words, &mut |_, _, value| {
        Ok(Value::String(value.to_owned()))
    })
}

/// Returns what `words`, those after the program's name, ask of `tree`, each value judged by `forms` as its word is read.
///
/// # Errors
///
/// [`Misread`], with `invalid_word`, `unknown_leaf` or `unknown_option`, the first that holds.
pub fn read_judged<'t>(
    tree: &'t Tree,
    words: &[OsString],
    forms: &mut Forms<'_>,
) -> Result<Invocation<'t>, Misread> {
    let words = texts(words)?;
    match named(tree, &words) {
        Some((leaf, end)) => of_leaf(leaf, &words, end, forms),
        None => of_none(tree, &words),
    }
}

/// Returns `words` as text, or `invalid_word` for the first that is not.
fn texts(words: &[OsString]) -> Result<Vec<&str>, Misread> {
    (words.iter().enumerate())
        .map(|(at, word)| word.to_str().ok_or_else(|| invalid_word(at)))
        .collect()
}

/// Returns whether `word` is an option.
fn is_option(word: &str) -> bool {
    word.starts_with("--")
}

/// Returns an option's name, the part of `word` before `=`, and its value after `=`, where it holds one.
pub(crate) fn split(word: &str) -> (&str, Option<&str>) {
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
    let command = command_of(&given);
    if !given.is_empty() && !tree.opens(&given) {
        return Err(unknown_leaf(tree, command, &given));
    }
    let (mut switches, mut version, mut misfit) = (Switches::default(), false, None);
    for word in words.iter().copied().filter(|word| is_option(word)) {
        let (name, inline) = split(word);
        let taken = match switches.with(name) {
            Some(with) => Some(with),
            None if name == VERSION => None,
            None => return Err(unknown_option(None, command, word)),
        };
        version |= taken.is_none();
        if inline.is_some() {
            misfit.get_or_insert_with(|| invalid_argument(None, command.clone(), name, SWITCH));
            continue;
        }
        if let Some(with) = taken {
            switches = with;
        }
    }
    if version && (switches.help || !given.is_empty()) {
        return Err(unknown_option(None, command, VERSION));
    }
    let given: Vec<String> = given.into_iter().map(str::to_owned).collect();
    let asked = match misfit {
        _ if switches.help && given.is_empty() => Asked::Help(given),
        _ if switches.help => Asked::Listing(given),
        Some(misread) => Asked::Refused(misread),
        None if version => Asked::Version,
        None => Asked::Listing(given),
    };
    Ok(Invocation {
        asked,
        switches,
        given: Vec::new(),
    })
}

/// Returns the line's `command` of the leaf of `path`: the program's name and the path.
pub(crate) fn command(path: &str) -> String {
    format!("{PROGRAM} {path}")
}

/// Reads `words`, whose word at `end` ends `leaf`'s path, each value judged by `forms`: `--help` of it, or a run with its arguments, or a refusal.
fn of_leaf<'t>(
    leaf: &'t LeafDescription,
    words: &[&str],
    end: usize,
    forms: &mut Forms<'_>,
) -> Result<Invocation<'t>, Misread> {
    let path = leaf.leaf().path.as_str();
    let command = command(path);
    let (mut switches, mut misfit) = (Switches::default(), None);
    let before = words.get(..end).unwrap_or_default();
    for word in before.iter().copied().filter(|word| is_option(word)) {
        let (name, inline) = split(word);
        match (switches.with(name), inline) {
            (Some(with), None) => switches = with,
            (Some(_), Some(_)) => {
                misfit.get_or_insert_with(|| {
                    invalid_argument(Some(leaf), command.clone(), name, SWITCH)
                });
            }
            (None, _) => return Err(unknown_option(Some(leaf), command, word)),
        }
    }
    let after = words.get(end + 1..).unwrap_or_default();
    let (args, switches, given) = leaf_words(leaf, &command, after, (switches, misfit), forms)?;
    if switches.help {
        let path = path.split(' ').map(str::to_owned).collect();
        return Ok(Invocation {
            asked: Asked::Help(path),
            switches,
            given,
        });
    }
    Ok(Invocation {
        asked: Asked::Run { leaf, args },
        switches,
        given,
    })
}

/// Reads `words`, those after `leaf`'s path: its options and its positional arguments, each value judged by `forms`, with the switches added to those before the path, after the refusal of a word before the path, where one does not fit; and the members of the options that they give.
///
/// # Errors
///
/// `unknown_option`, for the first word that is no option of the leaf, wherever a word that does not fit stands before it.
fn leaf_words(
    leaf: &LeafDescription,
    command: &str,
    words: &[&str],
    (mut switches, misfit): (Switches, Option<Misread>),
    forms: &mut Forms<'_>,
) -> Result<(Args, Switches, Vec<String>), Misread> {
    let options = options(leaf);
    let mut given: Vec<String> = Vec::new();
    let arguments = positionals(leaf);
    let mut gathered = Gathered {
        leaf,
        command,
        args: Map::new(),
        arguments: &arguments,
        next: 0,
        rest: None,
        misfit,
    };
    let mut words = words.iter().copied().peekable();
    while let Some(word) = words.next() {
        if !is_option(word) {
            gathered.positional(word, forms);
            continue;
        }
        let (name, inline) = split(word);
        let unfit: Option<Cow<'_, str>> = if let Some(with) = switches.with(name) {
            if inline.is_none() {
                switches = with;
            }
            inline.map(|_| SWITCH.into())
        } else if let Some((_, option)) = options.iter().find(|(word, _)| word == name) {
            if !given.contains(&option.member) {
                given.push(option.member.clone());
            }
            let value = match option.takes {
                Takes::Nothing => inline.map_or(Ok(Value::Bool(true)), |_| Err(SWITCH.into())),
                Takes::Value | Takes::List => {
                    match inline.or_else(|| words.next_if(|next| !is_option(next))) {
                        Some(value) => forms(leaf, &option.member, value)
                            .map_err(|Expected(expected)| Cow::Owned(expected)),
                        None if words.peek().is_some() => Err(DASHED.into()),
                        None => Err(VALUE.into()),
                    }
                }
            };
            let added =
                value.map(|value| add(&mut gathered.args, &option.member, option.takes, value));
            let excluded = || excluding(leaf, &option.member, &gathered.args);
            (added.and_then(|fits| fits.then_some(()).ok_or(ONCE.into())))
                .and_then(|()| excluded().map_or(Ok(()), |other| Err(without(other).into())))
                .err()
        } else {
            return Err(unknown_option(Some(leaf), command.to_owned(), name));
        };
        if let Some(expected) = unfit {
            gathered.unfit(name, &expected);
        }
    }
    Ok((gathered.bound(), switches, given))
}

/// What a leaf's words give as they are read, in their order.
struct Gathered<'g> {
    /// The leaf.
    leaf: &'g LeafDescription,
    /// The line's `command`.
    command: &'g str,
    /// The arguments given so far, by name.
    args: Map<String, Value>,
    /// The leaf's positional arguments, in the order of its template.
    arguments: &'g [Positional],
    /// The place among `arguments` of the next that a positional word is bound to.
    next: usize,
    /// The argument that takes every positional word left, with what it has taken of them: each word judged by `forms` where it gives a list, and as it is written where it gives one text.
    rest: Option<(&'g Positional, Vec<Value>)>,
    /// The refusal of the first word that does not fit.
    misfit: Option<Misread>,
}

impl<'g> Gathered<'g> {
    /// Keeps the refusal of `argument`, which is to be `expected`, where every word before it fits.
    fn unfit(&mut self, argument: &str, expected: &str) {
        let (leaf, command) = (self.leaf, self.command);
        (self.misfit).get_or_insert_with(|| {
            invalid_argument(Some(leaf), command.to_owned(), argument, expected)
        });
    }

    /// Binds `word` to the next positional argument, its value judged by `forms`, or keeps its refusal where the leaf takes none more or the value does not fit.
    fn positional(&mut self, word: &'g str, forms: &mut Forms<'_>) {
        if let Some((argument, _)) = self.rest {
            self.taken_left(argument, word, forms);
            return;
        }
        let argument = self.arguments.get(self.next);
        self.next += 1;
        match argument {
            Some(
                argument @ Positional {
                    member: _,
                    gives: Gives::Joined | Gives::Listed,
                },
            ) => {
                self.rest = Some((argument, Vec::new()));
                self.taken_left(argument, word, forms);
            }
            Some(
                argument @ Positional {
                    member: _,
                    gives: Gives::One,
                },
            ) => match forms(self.leaf, &argument.member, word) {
                Ok(value) => {
                    (self.args).insert(argument.member.clone(), value);
                }
                Err(Expected(expected)) => self.unfit(&argument.member, &expected),
            },
            None => self.unfit(&cut(word), NO_WORD),
        }
    }

    /// Adds `word` to what `argument`, which takes every positional word left, has taken: judged by `forms` where it gives a list, keeping its refusal where it does not fit, and as it is written where it gives one text.
    fn taken_left(&mut self, argument: &'g Positional, word: &'g str, forms: &mut Forms<'_>) {
        let value = match argument.gives {
            Gives::Listed => match forms(self.leaf, &argument.member, word) {
                Ok(value) => value,
                Err(Expected(expected)) => return self.unfit(&argument.member, &expected),
            },
            Gives::One | Gives::Joined => Value::String(word.to_owned()),
        };
        if let Some((_, taken)) = self.rest.as_mut() {
            taken.push(value);
        }
    }

    /// Returns the arguments, or the refusal of the first word that does not fit, or, where every word fits, of the first argument that the leaf needs and was not given.
    fn bound(mut self) -> Args {
        if let Some((argument, taken)) = self.rest.take() {
            let value = match argument.gives {
                Gives::Listed => Value::Array(taken),
                Gives::One | Gives::Joined => {
                    let words: Vec<&str> = taken.iter().filter_map(Value::as_str).collect();
                    Value::String(words.join(" "))
                }
            };
            (self.args).insert(argument.member.clone(), value);
        }
        if let Some(misread) = self.misfit {
            return Err(misread);
        }
        let missing = required(self.leaf)
            .into_iter()
            .find(|member| !self.args.contains_key(*member));
        let Some(member) = missing else {
            return Ok(self.args);
        };
        let positional = (self.arguments.iter()).any(|argument| argument.member == member);
        let argument = if positional {
            member.to_owned()
        } else {
            word_of(member)
        };
        Err(invalid_argument(
            Some(self.leaf),
            self.command.to_owned(),
            &argument,
            NEEDED,
        ))
    }
}

/// What an option that is given a value although it is a switch is to be.
const SWITCH: &str = "no value, since it is a switch";
/// What an option that is given no value is to be.
const VALUE: &str = "a value: the word after it, or what follows `=`";
/// What an option that is given no value is to be, where the word after it opens with `--`.
const DASHED: &str = "a value; one that opens with `--` is given after `=`";
/// What an option that takes one value, and is given twice, is to be.
const ONCE: &str = "given once, since it takes one value";
/// What a positional word that the leaf takes no argument for is to be.
const NO_WORD: &str = "no word, since the leaf takes no positional argument more";
/// What an argument that the leaf needs is to be.
const NEEDED: &str = "given, since the leaf needs it";

/// Returns what an option that `other`, an option given before it, excludes is to be.
fn without(other: &str) -> String {
    format!("not given, since `{}` excludes it", word_of(other))
}

/// Adds `value` to `args` as `member`, and returns whether it fits: an option that takes one value fits once, and a switch given again stays `true`.
fn add(args: &mut Map<String, Value>, member: &str, takes: Takes, value: Value) -> bool {
    match (takes, args.get_mut(member)) {
        (Takes::List, Some(Value::Array(values))) => values.push(value),
        (Takes::List, Some(_) | None) => {
            args.insert(member.to_owned(), Value::Array(vec![value]));
        }
        (Takes::Nothing, Some(_)) => {}
        (Takes::Value, Some(_)) => return false,
        (Takes::Nothing | Takes::Value, None) => {
            args.insert(member.to_owned(), value);
        }
    }
    true
}
