// SPDX-License-Identifier: Apache-2.0
//! The signatures of `JSONata`'s functions that an expression may name, each held to what `jsonata-core`'s evaluator does with a call of its function, and whether a call takes its context.
//!
//! The calls are evaluated by `jsonata-core` itself, and not through an `Expression`, since the mechanism refuses forms whose places the pin must still probe, such as `$toMillis` with two arguments.

use jsonata_core::evaluator::Evaluator;
use jsonata_core::parser;
use jsonata_core::value::JValue;
use kinegraph_jsonata::{Parameter, Signature, TakesContext, Type, Types};
use serde_json::{Value, json};

/// The codes by which the evaluator refuses a call by its function's signature: an argument that its place does not take, and a list whose items it does not.
const REFUSED: [&str; 2] = ["T0410", "T0412"];

/// The types in the order in which a place is given the first that it accepts.
const FITTING: [Type; 8] = [
    Type::String,
    Type::Number,
    Type::Boolean,
    Type::Object,
    Type::Array,
    Type::Function,
    Type::Null,
    Type::Missing,
];

/// Returns a value of `ty`, as an argument writes it: missing as a path that reads nothing, and a function as a regular expression.
fn sample(ty: Type) -> &'static str {
    match ty {
        Type::Boolean => "true",
        Type::Number => "2",
        Type::String => "\"ab\"",
        Type::Null => "null",
        Type::Array => "[]",
        Type::Object => "{\"a\": 1}",
        // A built-in's name would be called by a higher-order function, and a refusal of its own arguments would be read as one of this place.
        Type::Function => "/a/",
        Type::Missing => "nothing",
    }
}

/// Returns the first type of [`FITTING`] that `parameter` accepts.
fn fitting(parameter: &Parameter) -> Type {
    FITTING
        .into_iter()
        .find(|&ty| parameter.accepts(ty))
        .unwrap()
}

/// Returns what the evaluator gives of the call of `name` with `args` over `data`: its value, or the code by which it stops.
fn called(name: &str, args: &[&str], data: &Value) -> Result<JValue, String> {
    let text = format!("${name}({})", args.join(", "));
    let tree = parser::parse(&text).unwrap();
    Evaluator::new()
        .evaluate(&tree, &JValue::from(data.clone()))
        .map_err(|error| error.code().unwrap_or_default().to_owned())
}

/// Returns whether the evaluator refuses the call of `name` with `args` over `data` by its function's signature.
fn refused(name: &str, args: &[&str], data: &Value) -> bool {
    matches!(called(name, args, data), Err(code) if REFUSED.contains(&code.as_str()))
}

/// Holds each place of `signature` to the types that it accepts: each type in that place, with a value that fits in each other place, every place written, is refused by its signature exactly where the place does not accept it; but a missing last argument at an optional place after the first is dropped before the match, and so never refused.
fn holds_each_place(signature: &Signature) {
    let name = signature.name();
    let fits: Vec<&str> = signature
        .parameters()
        .iter()
        .map(|parameter| sample(fitting(parameter)))
        .collect();
    for (at, parameter) in signature.parameters().iter().enumerate() {
        let last = at > 0 && at + 1 == fits.len() && parameter.optional();
        for ty in Type::ALL {
            let mut args = fits.clone();
            args[at] = sample(ty);
            let dropped = last && ty == Type::Missing;
            assert_eq!(
                refused(name, &args, &json!({})),
                !parameter.accepts(ty) && !dropped,
                "${name}({args:?})"
            );
        }
    }
}

/// Holds `signature` to how many arguments it takes: a call that writes each place that it may not leave out is taken, where it leaves out one of those it is refused at a context that is no text, before which no function is given the context beyond its signature, and one argument past its last place is refused, but for a place that takes one or more.
fn holds_its_count(signature: &Signature) {
    let name = signature.name();
    let parameters = signature.parameters();
    let required: Vec<&str> = parameters
        .iter()
        .filter(|parameter| !parameter.optional())
        .map(|parameter| sample(fitting(parameter)))
        .collect();
    let context = parameters
        .first()
        .filter(|first| first.context())
        .map_or_else(|| json!({}), |first| value(fitting(first)));
    assert!(!refused(name, &required, &context), "${name}{required:?}");
    if let Some((_, fewer)) = required.split_last() {
        assert!(refused(name, fewer, &json!({})), "${name}{fewer:?}");
    }
    if !parameters.iter().any(Parameter::variadic) {
        let mut past: Vec<&str> = parameters
            .iter()
            .map(|parameter| sample(fitting(parameter)))
            .collect();
        past.push(past.last().copied().unwrap_or("2"));
        assert!(refused(name, &past, &json!({})), "${name}{past:?}");
    }
}

/// Returns the value of JSON that [`sample`] writes for `ty`.
fn value(ty: Type) -> Value {
    serde_json::from_str(sample(ty)).unwrap()
}

/// Holds a signature whose first place is marked `-` to taking its context for it: a call that writes each place after the first, where that is told to take it, and else only those that it may not leave out, is told to take it, and gives over a context that the first place accepts what the call that writes that context first gives; the call that writes the first place too is told to take none, and gives the same over another context.
fn holds_its_shift(signature: &Signature) {
    let name = signature.name();
    let Some((first, rest)) = signature.parameters().split_first() else {
        return;
    };
    if !first.context() {
        return;
    }
    let every: Vec<Type> = rest.iter().map(fitting).collect();
    let every_written: Vec<Types> = every.iter().copied().map(Types::from).collect();
    let after: Vec<Type> = if signature.takes_context(&every_written) == TakesContext::Yes {
        every
    } else {
        rest.iter()
            .filter(|parameter| !parameter.optional())
            .map(fitting)
            .collect()
    };
    let written: Vec<Types> = after.iter().copied().map(Types::from).collect();
    assert_eq!(
        signature.takes_context(&written),
        TakesContext::Yes,
        "${name}"
    );
    let ty = fitting(first);
    let args: Vec<&str> = after.iter().copied().map(sample).collect();
    let whole: Vec<&str> = [sample(ty)].into_iter().chain(args.clone()).collect();
    let given = called(name, &whole, &json!({}));
    assert!(
        !matches!(&given, Err(code) if REFUSED.contains(&code.as_str())),
        "${name}{whole:?}"
    );
    assert_eq!(called(name, &args, &value(ty)), given, "${name}{args:?}");
    let written: Vec<Types> = [ty].into_iter().chain(after).map(Types::from).collect();
    assert_eq!(
        signature.takes_context(&written),
        TakesContext::No,
        "${name}"
    );
    assert_eq!(called(name, &whole, &json!([7])), given, "${name}{whole:?}");
}

/// Each function of `JSONata`'s that an expression may name has its signature, which the evaluator holds to: the types that each place accepts, how many arguments a call takes, and the context that a place marked `-` takes.
///
/// Scenario: each of the 60 signatures, sorted by name and each found by its name; for each, a call with each type in each place, calls of each count about the places that may not be left out, and a call that leaves out a place marked `-`.
///
/// Expected behavior:
/// - there are 60, the five that an expression may not name are not among them, and each is found by its name: the count is what holds every row of the table to parse, since a row that does not is left out in silence;
/// - a call with a type in a place is refused by the signature, with `T0410` or `T0412`, exactly where the place does not accept the type, but for a missing last argument at an optional place, which is dropped;
/// - a call that writes each place that may not be left out is taken, one that leaves one of those out is refused at a context that is no text, and one past the last place is refused, but for `$zip`'s, which takes one or more;
/// - a call that leaves out a first place marked `-`, and writes each place after it where that is told to take the context, else only those that may not be left out, is told to take its context, and gives what the call that writes the context first gives; written, that place is told to take none, and the call gives the same over another context.
#[test]
fn each_function_s_signature_is_the_one_that_the_evaluator_holds_it_to() {
    let all = Signature::all();
    let names: Vec<&str> = all.iter().map(Signature::name).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();

    assert_eq!(names.len(), 60);
    assert_eq!(names, sorted);
    for name in ["eval", "now", "millis", "random", "shuffle"] {
        assert_eq!(Signature::of(name), None, "{name}");
    }
    for signature in all {
        assert_eq!(Signature::of(signature.name()), Some(signature));
        holds_each_place(signature);
        holds_its_count(signature);
        holds_its_shift(signature);
    }
}

/// A call takes its context where every typing of its arguments fits only from the second place, takes none where no typing does, and is undecided where some do and some do not; a function with no place marked `-` takes none.
///
/// Scenario: calls of `$lookup`, `$string`, `$keys`, `$substring`, `$fromMillis`, `$pad` and `$sum`, whose arguments are literals, or reads `p` and `q`, each of which may be any value of JSON or missing.
///
/// Expected behavior:
/// - `$lookup("secrets")` and `$string()` take it;
/// - `$keys($)`, `$keys(p)` with `p` anything, `$substring(p, 0, 3)`, `$string(p)`, `$string(p, true)` and `$sum(p)` take none, nor does `$substring(p, 0, 3, 4)`, which no typing fits;
/// - `$substring(p, 2)`, `$fromMillis(p)`, `$fromMillis(p, "[Y]")` and `$pad(p, q)` are undecided: `p` may be a text, which fits the first place, or a number, which fits only the second.
#[test]
fn a_call_takes_its_context_by_every_typing_by_none_or_undecided() {
    let read = Types::JSON;
    let text = Types::of(&json!("secrets"));
    let number = Types::of(&json!(2));
    let cases: [(&str, &[Types], TakesContext); 13] = [
        ("lookup", &[text], TakesContext::Yes),
        ("string", &[], TakesContext::Yes),
        ("keys", &[read], TakesContext::No),
        ("keys", &[Types::ANY], TakesContext::No),
        ("substring", &[read, number, number], TakesContext::No),
        (
            "substring",
            &[read, number, number, number],
            TakesContext::No,
        ),
        ("string", &[read], TakesContext::No),
        ("string", &[read, Types::of(&json!(true))], TakesContext::No),
        ("sum", &[read], TakesContext::No),
        ("substring", &[read, number], TakesContext::Undecided),
        ("fromMillis", &[read], TakesContext::Undecided),
        ("fromMillis", &[read, text], TakesContext::Undecided),
        ("pad", &[read, read], TakesContext::Undecided),
    ];

    for (name, written, takes) in cases {
        let signature = Signature::of(name).unwrap();
        assert_eq!(
            signature.takes_context(written),
            takes,
            "${name}{written:?}"
        );
    }
}

/// `jsonata-core` departs from the signatures three times, and a call's context is told as it does: it drops a last argument that is missing and stands at an optional place, but never the first; it gives `$contains`, `$replace`, `$split`, `$substringAfter` and `$substringBefore` the context before their one argument where it is a text; and it takes the one argument of `$sift` for its second place, whatever it holds.
///
/// Scenario: `$substring(2, 3, nothing)` and `$substring(p, 2, nothing)`; then `$replace("a")` and each of the five with one argument of any type; then `$sift(nothing)`, and `$sift(p)` with `p` any value of JSON or missing.
///
/// Expected behavior:
/// - at `"abcdef"`, `$substring(2, 3, nothing)` gives `"cde"`, as `$substring("abcdef", 2, 3)` does, and `$substring(p, 2, nothing)` is undecided, as `$substring(p, 2)` is;
/// - `$replace("a")` is taken at a text and refused at an object, by its count;
/// - each of the five, with one argument of any type, takes its context;
/// - `$sift(nothing)` gives `[]` at `[1]` and `null` at `null`, so it sifts its context, and `$sift(p)` takes its context.
#[test]
fn a_call_takes_its_context_as_jsonata_core_gives_it_beyond_the_signatures() {
    let number = Types::of(&json!(2));
    let substring = Signature::of("substring").unwrap();

    assert_eq!(
        called("substring", &["2", "3", "nothing"], &json!("abcdef")),
        Ok(JValue::string("cde"))
    );
    assert_eq!(
        substring.takes_context(&[Types::JSON, number, Type::Missing.into()]),
        TakesContext::Undecided
    );
    assert_eq!(
        called("replace", &["\"a\""], &json!("ab")),
        Ok(JValue::string("a"))
    );
    assert_eq!(
        called("replace", &["\"a\""], &json!({})),
        Err("T0410".to_owned())
    );
    for name in [
        "contains",
        "replace",
        "split",
        "substringAfter",
        "substringBefore",
    ] {
        let signature = Signature::of(name).unwrap();
        for ty in Type::ALL {
            let written = [Types::from(ty)];
            assert_eq!(
                signature.takes_context(&written),
                TakesContext::Yes,
                "${name}({ty:?})"
            );
        }
    }
    assert_eq!(
        called("sift", &["nothing"], &json!([1])),
        Ok(JValue::array(Vec::new()))
    );
    assert_eq!(called("sift", &["nothing"], &json!(null)), Ok(JValue::Null));
    assert_eq!(
        Signature::of("sift").unwrap().takes_context(&[Types::JSON]),
        TakesContext::Yes
    );
}
