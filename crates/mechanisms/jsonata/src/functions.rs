// SPDX-License-Identifier: Apache-2.0
//! `JSONata`'s functions that an expression may call: what each takes, what it gives, and
//! where it gives no value.
//!
//! The table follows each function's signature in `JSONata`, and what `jsonata-core` does
//! where the two part: a function whose signature gives a list may give one item alone
//! instead, as `$keys` of an object with one key does, so it gives any value here. The
//! five functions that an expression may never name are not in it, and `$toMillis` takes
//! its one text alone.

/// What a value is, in the words that JSON and `JSONata` share: what a function's
/// parameter takes, or what the function gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Json {
    /// Any value.
    Any,
    /// A boolean.
    Boolean,
    /// A number.
    Number,
    /// A text.
    Text,
    /// A list whose items are each this, or one such item alone, which a function reads as
    /// a list of one.
    List(&'static Json),
    /// An object.
    Object,
    /// A function: one of `JSONata`'s, named and not called, or a regular expression.
    Function,
    /// One of these.
    Either(&'static [Json]),
}

/// How a call passes the argument for a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passed {
    /// Once, always.
    Once,
    /// Once, or not at all.
    Optional,
    /// Once; where it is left out, what the call is evaluated at stands for it, as in
    /// `items.$string()`.
    OrContext,
    /// Once, or more times, each another argument.
    OnceOrMore,
}

/// One parameter of a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parameter {
    /// What the argument must be.
    pub takes: Json,
    /// How a call writes it.
    pub passed: Passed,
}

/// Where a function gives no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// Never: it gives a value whatever it is given, as `$exists` and `$count` do.
    Never,
    /// Where an argument may give none.
    WhereAnArgumentMayBe,
    /// Where an argument may give none, and where each is there too, as `$max` of an empty
    /// list does.
    EvenWithEachArgument,
}

/// One of `JSONata`'s functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Function {
    /// Its name, without the `$` that an expression writes before it.
    pub name: &'static str,
    /// What it gives, whatever it is given: [`Json::Any`] where that is not one thing.
    pub gives: Json,
    /// Where it gives no value.
    pub missing: Missing,
    /// Its parameters, in order.
    pub parameters: &'static [Parameter],
}

impl Function {
    /// Returns how many arguments a call writes at the least, where it writes the first.
    pub(crate) fn needed(&self) -> usize {
        self.parameters
            .iter()
            .filter(|parameter| !matches!(parameter.passed, Passed::Optional))
            .count()
    }
}

/// Returns the function named `name`, without its `$`, where an expression may call it.
pub(crate) fn function(name: &str) -> Option<&'static Function> {
    FUNCTIONS
        .binary_search_by(|function| function.name.cmp(name))
        .ok()
        .and_then(|at| FUNCTIONS.get(at))
}

/// Any value.
const ANY: Json = Json::Any;
/// A boolean.
const BOOLEAN: Json = Json::Boolean;
/// A number.
const NUMBER: Json = Json::Number;
/// A text.
const TEXT: Json = Json::Text;
/// An object.
const OBJECT: Json = Json::Object;
/// A function.
const FUNCTION: Json = Json::Function;
/// A list of any values.
const LIST: Json = Json::List(&ANY);
/// A list of numbers.
const NUMBERS: Json = Json::List(&NUMBER);
/// A text, or a function that finds one.
const TEXT_OR_FUNCTION: Json = Json::Either(&[TEXT, FUNCTION]);

/// Returns a parameter.passed once, always.
const fn once(takes: Json) -> Parameter {
    Parameter {
        takes,
        passed: Passed::Once,
    }
}

/// Returns a parameter.passed once, or not at all.
const fn optional(takes: Json) -> Parameter {
    Parameter {
        takes,
        passed: Passed::Optional,
    }
}

/// Returns a parameter.passed once, for which the context stands where it is left out.
const fn context(takes: Json) -> Parameter {
    Parameter {
        takes,
        passed: Passed::OrContext,
    }
}

/// Returns the function `name`, which gives `gives`, with `missing` and `parameters`.
const fn row(
    name: &'static str,
    gives: Json,
    missing: Missing,
    parameters: &'static [Parameter],
) -> Function {
    Function {
        name,
        gives,
        missing,
        parameters,
    }
}

/// It gives a value always.
const NEVER: Missing = Missing::Never;
/// It gives no value where an argument gives none.
const WHERE: Missing = Missing::WhereAnArgumentMayBe;
/// It may give no value where each argument is there.
const EVEN: Missing = Missing::EvenWithEachArgument;

/// The functions, sorted by name.
static FUNCTIONS: &[Function] = &[
    row("abs", NUMBER, WHERE, &[context(NUMBER)]),
    row("append", ANY, WHERE, &[once(ANY), once(ANY)]),
    row("assert", ANY, EVEN, &[once(BOOLEAN), optional(TEXT)]),
    row("average", NUMBER, EVEN, &[once(NUMBERS)]),
    row("base64decode", TEXT, WHERE, &[context(TEXT)]),
    row("base64encode", TEXT, WHERE, &[context(TEXT)]),
    row("boolean", BOOLEAN, WHERE, &[context(ANY)]),
    row("ceil", NUMBER, WHERE, &[context(NUMBER)]),
    row(
        "clone",
        ANY,
        WHERE,
        &[context(Json::Either(&[OBJECT, LIST]))],
    ),
    row(
        "contains",
        BOOLEAN,
        WHERE,
        &[context(TEXT), once(TEXT_OR_FUNCTION)],
    ),
    row("count", NUMBER, NEVER, &[once(LIST)]),
    row("decodeUrl", TEXT, WHERE, &[context(TEXT)]),
    row("decodeUrlComponent", TEXT, WHERE, &[context(TEXT)]),
    row("distinct", ANY, WHERE, &[once(ANY)]),
    row("each", ANY, EVEN, &[context(OBJECT), once(FUNCTION)]),
    row("encodeUrl", TEXT, WHERE, &[context(TEXT)]),
    row("encodeUrlComponent", TEXT, WHERE, &[context(TEXT)]),
    row("error", ANY, EVEN, &[optional(TEXT)]),
    row("exists", BOOLEAN, NEVER, &[once(ANY)]),
    row("filter", ANY, EVEN, &[once(LIST), once(FUNCTION)]),
    row("floor", NUMBER, WHERE, &[context(NUMBER)]),
    row(
        "formatBase",
        TEXT,
        WHERE,
        &[context(NUMBER), optional(NUMBER)],
    ),
    row("formatInteger", TEXT, WHERE, &[context(NUMBER), once(TEXT)]),
    row(
        "formatNumber",
        TEXT,
        WHERE,
        &[context(NUMBER), once(TEXT), optional(OBJECT)],
    ),
    row(
        "fromMillis",
        TEXT,
        WHERE,
        &[context(NUMBER), optional(TEXT), optional(TEXT)],
    ),
    row(
        "join",
        TEXT,
        WHERE,
        &[once(Json::List(&TEXT)), optional(TEXT)],
    ),
    row("keys", ANY, EVEN, &[context(ANY)]),
    row("length", NUMBER, WHERE, &[context(TEXT)]),
    row("lookup", ANY, EVEN, &[context(ANY), once(TEXT)]),
    row("lowercase", TEXT, WHERE, &[context(TEXT)]),
    row("map", ANY, EVEN, &[once(LIST), once(FUNCTION)]),
    row(
        "match",
        ANY,
        EVEN,
        &[context(TEXT), once(FUNCTION), optional(NUMBER)],
    ),
    row("max", NUMBER, EVEN, &[once(NUMBERS)]),
    row("merge", OBJECT, WHERE, &[once(Json::List(&OBJECT))]),
    row("min", NUMBER, EVEN, &[once(NUMBERS)]),
    row("not", BOOLEAN, WHERE, &[context(ANY)]),
    row(
        "number",
        NUMBER,
        WHERE,
        &[context(Json::Either(&[NUMBER, TEXT, BOOLEAN]))],
    ),
    row(
        "pad",
        TEXT,
        WHERE,
        &[context(TEXT), once(NUMBER), optional(TEXT)],
    ),
    row("parseInteger", NUMBER, WHERE, &[context(TEXT), once(TEXT)]),
    row("power", NUMBER, WHERE, &[context(NUMBER), once(NUMBER)]),
    row(
        "reduce",
        ANY,
        EVEN,
        &[once(LIST), once(FUNCTION), optional(ANY)],
    ),
    row(
        "replace",
        TEXT,
        WHERE,
        &[
            context(TEXT),
            once(TEXT_OR_FUNCTION),
            once(TEXT_OR_FUNCTION),
            optional(NUMBER),
        ],
    ),
    row("reverse", ANY, WHERE, &[once(LIST)]),
    row("round", NUMBER, WHERE, &[context(NUMBER), optional(NUMBER)]),
    row("sift", ANY, EVEN, &[context(OBJECT), optional(FUNCTION)]),
    row("single", ANY, EVEN, &[once(LIST), optional(FUNCTION)]),
    row("sort", ANY, WHERE, &[once(LIST), optional(FUNCTION)]),
    row(
        "split",
        Json::List(&TEXT),
        WHERE,
        &[context(TEXT), once(TEXT_OR_FUNCTION), optional(NUMBER)],
    ),
    row("spread", ANY, EVEN, &[context(ANY)]),
    row("sqrt", NUMBER, WHERE, &[context(NUMBER)]),
    row("string", TEXT, WHERE, &[context(ANY), optional(BOOLEAN)]),
    row(
        "substring",
        TEXT,
        WHERE,
        &[context(TEXT), once(NUMBER), optional(NUMBER)],
    ),
    row("substringAfter", TEXT, WHERE, &[context(TEXT), once(TEXT)]),
    row("substringBefore", TEXT, WHERE, &[context(TEXT), once(TEXT)]),
    row("sum", NUMBER, WHERE, &[once(NUMBERS)]),
    row("toMillis", NUMBER, WHERE, &[once(TEXT)]),
    row("trim", TEXT, WHERE, &[context(TEXT)]),
    row("type", TEXT, WHERE, &[once(ANY)]),
    row("uppercase", TEXT, WHERE, &[context(TEXT)]),
    row(
        "zip",
        ANY,
        WHERE,
        &[Parameter {
            takes: LIST,
            passed: Passed::OnceOrMore,
        }],
    ),
];

/// The table is sorted by name, so that a name is found in it by halves.
#[cfg(test)]
mod tests {
    use super::{FUNCTIONS, function};

    /// Each function of the table is found by its name, which only holds where the table is sorted.
    ///
    /// Scenario: each name of the table, looked up in turn, and a name that is not in it.
    ///
    /// Expected behavior:
    /// - each name finds its own row;
    /// - the other finds none.
    #[test]
    fn each_function_is_found_by_its_name() {
        for row in FUNCTIONS {
            assert_eq!(function(row.name).map(|found| found.name), Some(row.name));
        }
        assert_eq!(function("now"), None);
    }
}
