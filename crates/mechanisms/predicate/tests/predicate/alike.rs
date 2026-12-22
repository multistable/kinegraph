// SPDX-License-Identifier: Apache-2.0
//! Two predicates are equal where they are built alike: of one form, equal subjects and equal tests in the same places, a pattern by its text.

use kinegraph_predicate::{Comparand, Pattern, Predicate, Test};
use serde_json::json;

use crate::BOUNDS;

/// Returns `not` of `and` of a test of `a` and a test of `b` that matches `pattern`, each test as written here.
fn built(pattern: &str) -> Predicate<&'static str> {
    let tests = vec![
        Predicate::test("a", Test::Equals(json!({"k": [1, "x"]}))),
        Predicate::test("b", Test::Matches(Pattern::new(pattern, BOUNDS).unwrap())),
    ];
    Predicate::not(Predicate::and(tests, BOUNDS).unwrap(), BOUNDS).unwrap()
}

/// Two predicates built alike are equal, and two that differ in a form, a subject, a test, what stands beside a test, a pattern's text or the order of what they join are not.
///
/// Scenario: a predicate `not` of `and` of two tests is built twice alike; then once with a pattern of another text; `and` and `or` of the same two tests; the two tests in turn and in either order; two tests of `a` and of `b` of one operator; two `greater_than` of one subject against `1` and `"1"`.
///
/// Expected behavior:
/// - the two built alike are equal;
/// - every other pair is not.
#[test]
fn predicates_built_alike_are_equal_and_no_others() {
    assert_eq!(built("^x"), built("^x"));
    assert_ne!(built("^x"), built("^y"));
    let exists = |subject| Predicate::test(subject, Test::Exists);
    let joined = || vec![exists("a"), exists("b")];
    assert_ne!(
        Predicate::and(joined(), BOUNDS).unwrap(),
        Predicate::or(joined(), BOUNDS).unwrap()
    );
    assert_ne!(
        Predicate::and(joined(), BOUNDS).unwrap(),
        Predicate::and(vec![exists("b"), exists("a")], BOUNDS).unwrap()
    );
    assert_ne!(exists("a"), exists("b"));
    assert_ne!(exists("a"), Predicate::test("a", Test::NotExists));
    let number = Test::GreaterThan(Comparand::Number(1.into()));
    let text = Test::GreaterThan(Comparand::Text("1".to_owned()));
    assert_ne!(Predicate::test("a", number), Predicate::test("a", text));
}
