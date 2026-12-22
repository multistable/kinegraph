// SPDX-License-Identifier: Apache-2.0
//! The bounds of a predicate and of a pattern, each taken at the bound and one past it.

use kinegraph_predicate::{Bounds, Pattern, Predicate, Refusal, Test};

use crate::BOUNDS;

/// What joins a predicate, one level deeper.
type Join = fn(Predicate<&'static str>) -> Result<Predicate<&'static str>, Refusal>;

/// Returns a test of its own, to stand beside a deeper predicate in a join.
fn beside() -> Predicate<&'static str> {
    Predicate::test("b", Test::Exists)
}

/// Returns a predicate `depth` deep: a test, joined at each level above it by `join`.
fn built(depth: usize, join: Join) -> Result<Predicate<&'static str>, Refusal> {
    let mut predicate = Predicate::test("a", Test::Exists);
    for _ in 1..depth {
        predicate = join(predicate)?;
    }
    Ok(predicate)
}

/// A predicate as deep as the bound is built, and one a level deeper is refused as it is built, whichever operator joins it and wherever the deeper condition stands among those that it joins.
///
/// Scenario: a test within 63 levels of `not`, and within 63 levels of `and` and of `or`, the deeper condition first, last and in the middle of those that each level joins; then one level more of each.
///
/// Expected behavior:
/// - each predicate 64 deep is built;
/// - each 65 deep is refused as deep.
#[test]
fn a_predicate_is_refused_one_level_past_its_bound() {
    let joins: [Join; 7] = [
        |inner| Predicate::not(inner, BOUNDS),
        |inner| Predicate::and(vec![inner, beside()], BOUNDS),
        |inner| Predicate::and(vec![beside(), inner], BOUNDS),
        |inner| Predicate::and(vec![beside(), inner, beside()], BOUNDS),
        |inner| Predicate::or(vec![inner, beside()], BOUNDS),
        |inner| Predicate::or(vec![beside(), inner], BOUNDS),
        |inner| Predicate::or(vec![beside(), inner, beside()], BOUNDS),
    ];

    for join in joins {
        assert!(built(BOUNDS.depth, join).is_ok());
        assert_eq!(built(BOUNDS.depth + 1, join).err(), Some(Refusal::Deep));
    }
}

/// What joins others is one deeper than the deepest of them, and no deeper for joining many.
///
/// Scenario: a predicate 63 deep and a test, joined by `and`; then a hundred tests joined by `or`, which is 2 deep, within 62 levels of `not`, and within one level more.
///
/// Expected behavior:
/// - the first two are built, each 64 deep;
/// - the third is refused as deep.
#[test]
fn what_joins_others_is_one_deeper_than_the_deepest_of_them() {
    let deep = built(BOUNDS.depth - 1, |inner| Predicate::not(inner, BOUNDS)).unwrap();
    let wide: Vec<_> = (0..100)
        .map(|_| Predicate::test("a", Test::Exists))
        .collect();

    assert!(Predicate::and(vec![Predicate::test("b", Test::Exists), deep], BOUNDS).is_ok());
    let mut predicate = Predicate::or(wide, BOUNDS).unwrap();
    for _ in 2..BOUNDS.depth {
        predicate = Predicate::not(predicate, BOUNDS).unwrap();
    }
    assert_eq!(Predicate::not(predicate, BOUNDS).err(), Some(Refusal::Deep));
}

/// A pattern of as many code points as the bound is built, and one of one more is refused, however many bytes each holds.
///
/// Scenario: patterns of 8,192 code points and of 8,193, first of a letter of one byte and then of one of two bytes.
///
/// Expected behavior:
/// - each pattern of 8,192 code points is built;
/// - each of 8,193 is refused as long, with the code points that it holds.
#[test]
fn a_pattern_is_refused_one_code_point_past_its_bound() {
    for letter in ["a", "é"] {
        let at = letter.repeat(BOUNDS.characters);
        let past = letter.repeat(BOUNDS.characters + 1);

        assert!(Pattern::new(&at, BOUNDS).is_ok(), "{letter}");
        assert_eq!(
            Pattern::new(&past, BOUNDS).err(),
            Some(Refusal::Long {
                characters: BOUNDS.characters + 1
            }),
            "{letter}"
        );
    }
}

/// A pattern that the `regex` crate does not read is refused as unread.
///
/// Scenario: a look-behind, a back-reference and a group that is never closed.
///
/// Expected behavior:
/// - each is refused as unread.
#[test]
fn a_pattern_that_the_regex_crate_does_not_read_is_refused() {
    for text in ["(?<=a)b", r"(a)\1", "(a"] {
        assert_eq!(
            Pattern::new(text, BOUNDS).err(),
            Some(Refusal::Unread),
            "{text}"
        );
    }
}

/// A pattern that builds within its bound is built, and one that builds past it is refused as large, however few code points it holds. The two below stand on each side of the bound as the `regex` crate counts what it builds today: where a release of the crate moves them, this check fails, and the bound is to be looked at again.
///
/// Scenario: `\w{200}c` and `\w{300}c`, each of fewer than ten code points.
///
/// Expected behavior:
/// - the first is built;
/// - the second is refused as large.
#[test]
fn a_pattern_is_refused_where_it_builds_past_its_bound() {
    assert!(Pattern::new(r"\w{200}c", BOUNDS).is_ok());
    assert_eq!(
        Pattern::new(r"\w{300}c", BOUNDS).err(),
        Some(Refusal::Large)
    );
}

/// The bounds are the caller's: a predicate and a pattern are held to the numbers that their caller gives, whatever they are.
///
/// Scenario: bounds of 3 levels, 10 code points and 100,000 bytes built; a test within 2 predicates `not` and within 3; a pattern of 10 code points and of 11; and `a{100}` and `a{10000}`.
///
/// Expected behavior:
/// - the first of each pair is built;
/// - the second is refused: as deep, as long, and as large.
#[test]
fn the_bounds_are_the_ones_that_the_caller_gives() {
    let small = Bounds {
        depth: 3,
        characters: 10,
        built: 100_000,
    };
    let negated = |levels: usize| -> Result<Predicate<&'static str>, Refusal> {
        let mut predicate = Predicate::test("a", Test::Exists);
        for _ in 1..levels {
            predicate = Predicate::not(predicate, small)?;
        }
        Ok(predicate)
    };
    assert!(negated(3).is_ok());
    assert_eq!(negated(4).err(), Some(Refusal::Deep));
    assert!(Pattern::new(&"a".repeat(10), small).is_ok());
    assert_eq!(
        Pattern::new(&"a".repeat(11), small).err(),
        Some(Refusal::Long { characters: 11 })
    );
    assert!(Pattern::new("a{100}", small).is_ok());
    assert_eq!(Pattern::new("a{10000}", small).err(), Some(Refusal::Large));
}
