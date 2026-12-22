// SPDX-License-Identifier: Apache-2.0
//! What one of `JSONata`'s functions takes, by its signature, written as `JSONata`'s
//! reference writes it, and whether a call takes its context for its first argument.

use std::fmt;
use std::iter::Peekable;
use std::str::Chars;

use serde_json::Value;

/// What a value is to a signature: one of `JSONata`'s types, or missing, which `JSONata`
/// calls undefined and its signatures accept in every place but a function's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Type {
    /// `b`.
    Boolean,
    /// `n`.
    Number,
    /// `s`.
    String,
    /// `l`.
    Null,
    /// `a`.
    Array,
    /// `o`.
    Object,
    /// `f`: one of `JSONata`'s functions, or a regular expression.
    Function,
    /// No value at all, as a path that reads nothing gives.
    Missing,
}

impl Type {
    /// Each type, in the order of the cases.
    pub const ALL: [Self; 8] = [
        Self::Boolean,
        Self::Number,
        Self::String,
        Self::Null,
        Self::Array,
        Self::Object,
        Self::Function,
        Self::Missing,
    ];

    /// Returns the type of the one letter `letter` of a signature, which says one type.
    fn of_letter(letter: char) -> Option<Self> {
        Some(match letter {
            'b' => Self::Boolean,
            'n' => Self::Number,
            's' => Self::String,
            'l' => Self::Null,
            'a' => Self::Array,
            'o' => Self::Object,
            'f' => Self::Function,
            _ => return None,
        })
    }

    /// Returns the one bit of the type in [`Types`].
    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// A set of [`Type`]s: what an argument may hold, or what a place of a signature accepts.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Types(u8);

impl Types {
    /// Every type: what `x` accepts, and what an argument may hold where nothing more is
    /// known of it.
    pub const ANY: Self = Self(u8::MAX);
    /// Any value of JSON, or missing: every type but a function, as `j` accepts.
    pub const JSON: Self = Self(!Type::Function.bit());

    /// Returns the type of `value`, alone.
    #[must_use]
    pub fn of(value: &Value) -> Self {
        Self::from(match value {
            Value::Null => Type::Null,
            Value::Bool(_) => Type::Boolean,
            Value::Number(_) => Type::Number,
            Value::String(_) => Type::String,
            Value::Array(_) => Type::Array,
            Value::Object(_) => Type::Object,
        })
    }

    /// Returns whether the set holds `ty`.
    #[must_use]
    pub const fn contains(self, ty: Type) -> bool {
        self.0 & ty.bit() != 0
    }

    /// Returns each type that the set holds, in the order of [`Type::ALL`].
    pub fn iter(self) -> impl Iterator<Item = Type> {
        Type::ALL.into_iter().filter(move |&ty| self.contains(ty))
    }

    /// Returns the set with `ty` too.
    const fn with(self, ty: Type) -> Self {
        Self(self.0 | ty.bit())
    }

    /// Returns what a place of a signature written as the one letter `letter` accepts,
    /// alone or as the items of `a<…>`: the type that it says, or what `x` and `j` say,
    /// and an `a` alone accepts any value, which is taken as a list of one; each but
    /// `f` with missing.
    fn of_place(letter: char) -> Option<Self> {
        let types = match letter {
            'x' | 'a' => return Some(Self::ANY),
            'j' => return Some(Self::JSON),
            'f' => return Some(Type::Function.into()),
            letter => Self::from(Type::of_letter(letter)?),
        };
        Some(types.with(Type::Missing))
    }
}

impl From<Type> for Types {
    fn from(ty: Type) -> Self {
        Self(ty.bit())
    }
}

impl FromIterator<Type> for Types {
    fn from_iter<T: IntoIterator<Item = Type>>(types: T) -> Self {
        types.into_iter().fold(Self::default(), Self::with)
    }
}

impl fmt::Debug for Types {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_set().entries(self.iter()).finish()
    }
}

/// One place of a signature: the types that it accepts, and its marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    /// What it accepts, by its letter or its choice in parentheses.
    types: Types,
    /// What each item of a list in it is, where it is written `a<…>`.
    items: Option<Types>,
    /// Whether a call may leave it out: `?`, or `-`.
    optional: bool,
    /// Whether a call that leaves it out takes its context for it: `-`.
    context: bool,
    /// Whether it takes one argument or more: `+`.
    variadic: bool,
}

impl Parameter {
    /// Returns whether a value of `ty` fits the place, as `JSONata` checks an argument
    /// against it: by its letter, where `a<…>` takes a value that is no list as a list of
    /// one, and so checks it against its items.
    #[must_use]
    pub fn accepts(&self, ty: Type) -> bool {
        match self.items {
            Some(items) if !matches!(ty, Type::Array | Type::Missing) => items.contains(ty),
            Some(_) | None => self.types.contains(ty),
        }
    }

    /// Returns whether a call may leave the place out: it is marked `?` or `-`.
    #[must_use]
    pub const fn optional(&self) -> bool {
        self.optional
    }

    /// Returns whether a call that leaves the place out takes its context for it: it is
    /// marked `-`.
    #[must_use]
    pub const fn context(&self) -> bool {
        self.context
    }

    /// Returns whether the place takes one argument or more: it is marked `+`.
    #[must_use]
    pub const fn variadic(&self) -> bool {
        self.variadic
    }
}

/// Whether a call takes its context for the first argument of its function, which a
/// signature says by `-`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TakesContext {
    /// It does, by every typing of its arguments that its function takes.
    Yes,
    /// It does by no typing of its arguments.
    No,
    /// It does by some typings of its arguments, and by others it does not.
    Undecided,
}

/// The functions before whose one argument `jsonata-core` puts the context where it is a
/// text, beyond what their signatures say: `$replace("a")` at a text is taken, where its
/// signature, which requires two arguments after the first, refuses it.
const TEXT_FIRST: [&str; 5] = [
    "contains",
    "replace",
    "split",
    "substringAfter",
    "substringBefore",
];

/// The function whose one argument `jsonata-core` takes for its second place, whatever that
/// argument holds, so that a call with one argument takes the context for its first:
/// `$sift(nothing)` at `[1]` gives `[]`, where its signature lets a missing argument stand in
/// the first place.
const CALLBACK_ALONE: &str = "sift";

/// What one of `JSONata`'s functions takes: its signature. What it says that the function
/// gives is read and not kept: `JSONata` gives a list of one as its item, so a signature's
/// `a<s>` gives a text as often as a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    /// The function's name, without `$`.
    name: &'static str,
    /// Its places, in order.
    parameters: Vec<Parameter>,
}

impl Signature {
    /// Returns the signature of the function `name`, written in `JSONata`'s notation as
    /// `text`, such as `<s-nn?:s>`; none where `text` is no signature that this reads.
    pub(crate) fn parse(name: &'static str, text: &str) -> Option<Self> {
        let inner = text.strip_prefix('<')?.strip_suffix('>')?;
        let (places, result) = match separator(inner) {
            Some(at) => (inner.get(..at)?, Some(inner.get(at + 1..)?)),
            None => (inner, None),
        };
        let mut letters = places.chars().peekable();
        let mut parameters = Vec::new();
        while letters.peek().is_some() {
            parameters.push(parameter(&mut letters)?);
        }
        if let Some(result) = result {
            let mut letters = result.chars().peekable();
            place(&mut letters)?;
            letters.next().is_none().then_some(())?;
        }
        Some(Self { name, parameters })
    }

    /// Returns the function's name, without `$`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Returns its places, in order.
    #[must_use]
    pub fn parameters(&self) -> &[Parameter] {
        &self.parameters
    }

    /// Returns whether a call with the arguments `written`, the value of a `~>` first,
    /// takes its context for its first argument, over every typing of them: each argument
    /// one of its types. A typing takes the context where its function takes it only
    /// counted from the second place, as `JSONata` matches the types of the arguments
    /// against the places, the first place left out where nothing fits it; a typing that
    /// fits neither way is refused, and takes nothing. A signature with no `-` takes none.
    /// `jsonata-core` departs from the signatures three times, and the answer goes as it
    /// does: a last argument that is missing and stands at an optional place is dropped
    /// before the match, but never the first; a call with one argument of `$contains`,
    /// `$replace`, `$split`, `$substringAfter` or `$substringBefore` takes the context,
    /// whatever that argument holds, since the context is put before it where it is a
    /// text, so that one that no place accepts, as `$contains(2)`, is told to take it; and
    /// a call of `$sift` with one argument takes the context, whatever that argument holds.
    #[must_use]
    pub fn takes_context(&self, written: &[Types]) -> TakesContext {
        if !self.parameters.iter().any(Parameter::context) {
            return TakesContext::No;
        }
        let one = written.len() == 1;
        if one && (TEXT_FIRST.contains(&self.name) || self.name == CALLBACK_ALONE) {
            return TakesContext::Yes;
        }
        let mut seen = Seen::default();
        self.typings(written, &mut Vec::with_capacity(written.len()), &mut seen);
        match seen {
            Seen {
                takes: true,
                leaves: false,
            } => TakesContext::Yes,
            Seen {
                takes: true,
                leaves: true,
            } => TakesContext::Undecided,
            Seen {
                takes: false,
                leaves: _,
            } => TakesContext::No,
        }
    }

    /// Sees each typing of `written` after `typing`, until it has seen both answers.
    fn typings(&self, written: &[Types], typing: &mut Vec<Type>, seen: &mut Seen) {
        if seen.takes && seen.leaves {
            return;
        }
        let Some((next, rest)) = written.split_first() else {
            match fits(&self.parameters, kept(&self.parameters, typing)) {
                Some(true) => seen.takes = true,
                Some(false) => seen.leaves = true,
                None => {}
            }
            return;
        };
        for ty in next.iter() {
            typing.push(ty);
            self.typings(rest, typing, seen);
            typing.pop();
        }
    }
}

/// What the typings of a call have shown: one that takes its context, one that fits and
/// does not.
#[derive(Default)]
struct Seen {
    /// A typing takes its context.
    takes: bool,
    /// A typing fits and takes no context.
    leaves: bool,
}

/// Returns the arguments of `typing` that `jsonata-core` matches against `parameters`: it
/// drops each last one that is missing and stands at an optional place, but never the
/// first.
fn kept<'a>(parameters: &[Parameter], typing: &'a [Type]) -> &'a [Type] {
    let mut end = typing.len();
    while end > 1
        && typing.get(end - 1) == Some(&Type::Missing)
        && parameters.get(end - 1).is_some_and(Parameter::optional)
    {
        end -= 1;
    }
    typing.get(..end).unwrap_or(typing)
}

/// Returns whether arguments of the types `typing` fit `parameters`, as `JSONata` matches
/// them, each place taking as many as it may first, and then fewer: none where they do
/// not fit, and else whether a place marked `-` was left out, so that the call takes its
/// context for it.
fn fits(parameters: &[Parameter], typing: &[Type]) -> Option<bool> {
    let Some((parameter, rest)) = parameters.split_first() else {
        return typing.is_empty().then_some(false);
    };
    let most = if parameter.variadic {
        typing.len()
    } else {
        typing.len().min(1)
    };
    let least = usize::from(!parameter.optional);
    (least..=most).rev().find_map(|count| {
        let (taken, after) = typing.split_at_checked(count)?;
        if !taken.iter().all(|&ty| parameter.accepts(ty)) {
            return None;
        }
        fits(rest, after).map(|took| took || (count == 0 && parameter.context))
    })
}

/// Returns where the `:` that ends the places of a signature's `inner` text stands: the
/// first outside every `<…>`, as a function's place may write its own signature, such as
/// `f<s:o>`.
fn separator(inner: &str) -> Option<usize> {
    let mut depth = 0_usize;
    inner.char_indices().find_map(|(at, letter)| {
        match letter {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => return Some(at),
            _ => {}
        }
        None
    })
}

/// Reads one place of a signature from `letters`, with its mark.
fn parameter(letters: &mut Peekable<Chars<'_>>) -> Option<Parameter> {
    let (types, items) = place(letters)?;
    let mark = letters.next_if(|letter| matches!(letter, '?' | '+' | '-'));
    Some(Parameter {
        types,
        items,
        optional: matches!(mark, Some('?' | '-')),
        context: mark == Some('-'),
        variadic: mark == Some('+'),
    })
}

/// Reads what one place accepts from `letters`: a choice in parentheses, in which each
/// letter says its type alone and missing is accepted, or one letter, with `a<…>`'s
/// items and the signature of `f<…>`, which is read past and not kept, as `JSONata`
/// checks no argument against it.
fn place(letters: &mut Peekable<Chars<'_>>) -> Option<(Types, Option<Types>)> {
    let letter = letters.next()?;
    if letter == '(' {
        let mut types = Types::from(Type::Missing);
        while let Some(letter) = letters.next_if(|&letter| letter != ')') {
            types = types.with(Type::of_letter(letter)?);
        }
        letters.next()?;
        return Some((types, None));
    }
    let types = Types::of_place(letter)?;
    if letters.next_if_eq(&'<').is_none() {
        return Some((types, None));
    }
    match letter {
        'a' => {
            let (items, _) = place(letters)?;
            letters.next_if_eq(&'>')?;
            Some((types, Some(items)))
        }
        'f' => {
            let mut depth = 1_usize;
            while depth > 0 {
                match letters.next()? {
                    '<' => depth += 1,
                    '>' => depth -= 1,
                    _ => {}
                }
            }
            Some((types, None))
        }
        _ => None,
    }
}
