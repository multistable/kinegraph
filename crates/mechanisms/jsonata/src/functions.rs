// SPDX-License-Identifier: Apache-2.0
//! `JSONata`'s functions that an expression may call: what each takes, what it gives, and
//! where it gives no value.
//!
//! The table follows each function's signature in `JSONata`, and what `jsonata-core` does
//! where the two part: a function whose signature gives a list may give one item alone
//! instead, as `$keys` of an object with one key does, so it gives any value here. The
//! five functions that an expression may never name are not in it, and `$toMillis` takes
//! its one text alone.

/// A type of `JSONata`'s own, of what a function's parameter takes or of what the function
/// gives: a boolean, a number, a text, a list, an object, a function, or any value. It is
/// not a type that a schema states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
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
    List(&'static Type),
    /// An object.
    Object,
    /// A function: one of `JSONata`'s, named and not called, or a regular expression.
    Function,
    /// One of these.
    Either(&'static [Type]),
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
    pub takes: Type,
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
    /// What it gives, whatever it is given: [`Type::Any`] where that is not one thing.
    pub gives: Type,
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
const ANY: Type = Type::Any;
/// A boolean.
const BOOLEAN: Type = Type::Boolean;
/// A number.
const NUMBER: Type = Type::Number;
/// A text.
const TEXT: Type = Type::Text;
/// An object.
const OBJECT: Type = Type::Object;
/// A function.
const FUNCTION: Type = Type::Function;
/// A list of any values.
const LIST: Type = Type::List(&ANY);
/// A list of numbers.
const NUMBERS: Type = Type::List(&NUMBER);
/// A text, or a function that finds one.
const TEXT_OR_FUNCTION: Type = Type::Either(&[TEXT, FUNCTION]);

/// Returns a parameter.passed once, always.
const fn once(takes: Type) -> Parameter {
    Parameter {
        takes,
        passed: Passed::Once,
    }
}

/// Returns a parameter.passed once, or not at all.
const fn optional(takes: Type) -> Parameter {
    Parameter {
        takes,
        passed: Passed::Optional,
    }
}

/// Returns a parameter.passed once, for which the context stands where it is left out.
const fn context(takes: Type) -> Parameter {
    Parameter {
        takes,
        passed: Passed::OrContext,
    }
}

/// Returns the function `name`, which gives `gives`, with `missing` and `parameters`.
const fn row(
    name: &'static str,
    gives: Type,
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
        &[context(Type::Either(&[OBJECT, LIST]))],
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
        &[once(Type::List(&TEXT)), optional(TEXT)],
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
    row("merge", OBJECT, WHERE, &[once(Type::List(&OBJECT))]),
    row("min", NUMBER, EVEN, &[once(NUMBERS)]),
    row("not", BOOLEAN, WHERE, &[context(ANY)]),
    row(
        "number",
        NUMBER,
        WHERE,
        &[context(Type::Either(&[NUMBER, TEXT, BOOLEAN]))],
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
        Type::List(&TEXT),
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

/// The table is sorted by name, so that a name is found in it by halves, and each row says
/// where the context stands for a left-out argument as `jsonata-core` does.
#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{FUNCTIONS, Passed, Type, function};
    use crate::Expression;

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

    /// Returns, for the function `name`, a value that its first parameter takes, and the
    /// arguments that a call needs after it, without those that it may leave out.
    fn call(name: &str) -> (Value, &'static str) {
        match name {
            "abs" | "ceil" | "floor" | "round" => (json!(-2.5), ""),
            "sqrt" => (json!(4), ""),
            "power" => (json!(2), "3"),
            "formatBase" => (json!(10), ""),
            "formatInteger" => (json!(12), "\"w\""),
            "formatNumber" => (json!(12.5), "\"#0.0\""),
            "fromMillis" => (json!(0), ""),
            "string" | "type" | "exists" => (json!(1), ""),
            "boolean" | "not" | "assert" => (json!(true), ""),
            "number" => (json!("2"), ""),
            "error" => (json!("stop"), ""),
            "base64encode" | "lowercase" | "uppercase" | "length" => (json!("abc"), ""),
            "base64decode" => (json!("YWJj"), ""),
            "encodeUrl" | "encodeUrlComponent" => (json!("a b"), ""),
            "decodeUrl" | "decodeUrlComponent" => (json!("a%20b"), ""),
            "trim" => (json!(" a "), ""),
            "contains" => (json!("abc"), "\"b\""),
            "match" => (json!("abc"), "/b/"),
            "replace" => (json!("abc"), "\"b\", \"x\""),
            "split" => (json!("a,b"), "\",\""),
            "pad" => (json!("a"), "3"),
            "parseInteger" => (json!("12"), "\"#0\""),
            "substring" => (json!("abc"), "1"),
            "substringAfter" | "substringBefore" => (json!("a-b"), "\"-\""),
            "toMillis" => (json!("2024-01-01T10:00:00Z"), ""),
            "clone" | "keys" | "spread" => (json!({"a": 1}), ""),
            "lookup" => (json!({"a": 1}), "\"a\""),
            "each" => (json!({"a": 1}), "$string"),
            "sift" => (json!({"a": 1, "b": 0}), "$boolean"),
            "average" | "count" | "max" | "min" | "sum" | "reverse" | "zip" => (json!([1, 2]), ""),
            "distinct" => (json!([1, 1]), ""),
            "sort" => (json!([2, 1]), ""),
            "single" => (json!([1]), ""),
            "join" => (json!(["a", "b"]), ""),
            "merge" => (json!([{"a": 1}, {"b": 2}]), ""),
            "append" => (json!([1]), "2"),
            "filter" => (json!([1, 0]), "$boolean"),
            "map" => (json!([1, 2]), "$string"),
            "reduce" => (json!([1, 2]), "$append"),
            other => panic!("no call is written for {other}"),
        }
    }

    /// Where a row says that the context stands for a left-out first argument, a call that leaves it out, evaluated at a value, gives what the call that writes the value gives; and where the row says otherwise, the call that leaves it out is refused or gives something else. The context stands only where a call writes fewer arguments than the function needs.
    ///
    /// Scenario: for each function of the table, a value that its first parameter takes, read from an object; then `$f(v, …)`, and `v.$f(…)` with the arguments that the function needs after it; and `v.$formatBase(2)`, which writes as many arguments as `$formatBase` needs.
    ///
    /// Expected behavior:
    /// - the call that writes the value gives a value, but for `$error`, which stops;
    /// - where the row says `OrContext`, the two calls give the same;
    /// - elsewhere, the call that leaves the value out is refused, or gives something else;
    /// - `v.$formatBase(2)` gives what `$formatBase(2)` gives, and the context stands for nothing.
    #[test]
    fn a_left_out_argument_is_the_context_where_the_row_says_so() {
        let mut otherwise = Vec::new();
        for row in FUNCTIONS {
            let (value, rest) = call(row.name);
            let data = json!({"v": value});
            let after = if rest.is_empty() { "" } else { ", " };
            let written = Expression::parse(&format!("${}(v{after}{rest})", row.name))
                .unwrap()
                .evaluate(&data);
            let left_out = Expression::parse(&format!("v.${}({rest})", row.name))
                .map(|expression| expression.evaluate(&data));
            let context = row
                .parameters
                .first()
                .is_some_and(|first| matches!(first.passed, Passed::OrContext));

            if written.is_err() != (row.name == "error")
                || context != (left_out == Ok(written.clone()))
            {
                otherwise.push((row.name, written, left_out));
            }
        }
        let data = json!({"v": 10});
        let all = |text: &str| Expression::parse(text).unwrap().evaluate(&data);

        assert_eq!(otherwise, Vec::new());
        assert_eq!(all("v.$formatBase(2)"), all("$formatBase(2)"));
    }

    /// A parameter that takes a list takes one of its items alone, which the function reads as a list of one: a call given the item gives what the call given a list of that item gives.
    ///
    /// Scenario: for each function of the table whose first parameter takes a list, the first item of a list that the parameter takes, read from an object alone and within a list of one, with the arguments that the function needs after it.
    ///
    /// Expected behavior:
    /// - the two calls give the same, for each function.
    #[test]
    fn a_parameter_that_takes_a_list_takes_one_item_as_a_list_of_one() {
        let mut otherwise = Vec::new();
        let mut asked = Vec::new();
        for row in FUNCTIONS {
            if !row
                .parameters
                .first()
                .is_some_and(|first| matches!(first.takes, Type::List(_)))
            {
                continue;
            }
            let (list, rest) = call(row.name);
            let item = list[0].clone();
            let after = if rest.is_empty() { "" } else { ", " };
            let expression = Expression::parse(&format!("${}(v{after}{rest})", row.name)).unwrap();
            let alone = expression.evaluate(&json!({"v": item}));
            let within = expression.evaluate(&json!({"v": [item]}));

            asked.push(row.name);
            if alone != within {
                otherwise.push((row.name, alone, within));
            }
        }

        assert_eq!(otherwise, Vec::new());
        assert_eq!(asked.len(), 14, "{asked:?}");
    }
}
