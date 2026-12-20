// SPDX-License-Identifier: Apache-2.0
//! The bounds of a predicate and of a pattern, each taken at the bound and one past it.

use kinegraph_predicate::{MOST_CHARACTERS, MOST_DEPTH, Pattern, Predicate, Refusal, Test};

/// What joins a predicate, one level deeper.
type Join = fn(Predicate<&'static str>) -> Result<Predicate<&'static str>, Refusal>;

/// Returns a predicate `depth` deep: a test, joined at each level above it by `join`.
fn built(depth: usize, join: Join) -> Result<Predicate<&'static str>, Refusal> {
    let mut predicate = Predicate::test("a", Test::Exists);
    for _ in 1..depth {
        predicate = join(predicate)?;
    }
    Ok(predicate)
}

/// A predicate as deep as the bound is built, and one a level deeper is refused as it is built, whichever operator joins it.
///
/// Scenario: a test within 63 levels of `not`, of `and` and of `or`, each beside a test at every level; then one level more of each.
///
/// Expected behavior:
/// - each predicate 64 deep is built;
/// - each 65 deep is refused as deep.
#[test]
fn a_predicate_is_refused_one_level_past_its_bound() {
    let joins: [Join; 3] = [
        Predicate::not,
        |inner| Predicate::and(vec![Predicate::test("b", Test::Exists), inner]),
        |inner| Predicate::or(vec![inner, Predicate::test("b", Test::Exists)]),
    ];

    for join in joins {
        assert!(built(MOST_DEPTH, join).is_ok());
        assert_eq!(built(MOST_DEPTH + 1, join).err(), Some(Refusal::Deep));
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
    let deep = built(MOST_DEPTH - 1, Predicate::not).unwrap();
    let wide: Vec<_> = (0..100)
        .map(|_| Predicate::test("a", Test::Exists))
        .collect();

    assert!(Predicate::and(vec![Predicate::test("b", Test::Exists), deep]).is_ok());
    let mut predicate = Predicate::or(wide).unwrap();
    for _ in 2..MOST_DEPTH {
        predicate = Predicate::not(predicate).unwrap();
    }
    assert_eq!(Predicate::not(predicate).err(), Some(Refusal::Deep));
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
        let at = letter.repeat(MOST_CHARACTERS);
        let past = letter.repeat(MOST_CHARACTERS + 1);

        assert!(Pattern::new(&at).is_ok(), "{letter}");
        assert_eq!(
            Pattern::new(&past).err(),
            Some(Refusal::Long {
                characters: MOST_CHARACTERS + 1
            }),
            "{letter}"
        );
    }
}

/// A pattern that the `regex` crate does not read, or reads as larger than it builds, is refused with what the crate says.
///
/// Scenario: a look-behind, a back-reference, a group that is never closed, and a short pattern whose repetitions build past the crate's size.
///
/// Expected behavior:
/// - each is refused as unread, with words of the crate's own.
#[test]
fn a_pattern_that_the_regex_crate_does_not_build_is_refused() {
    for text in ["(?<=a)b", r"(a)\1", "(a", r"\w{1000}{1000}"] {
        let Some(Refusal::Unread { message }) = Pattern::new(text).err() else {
            panic!("{text} is not refused as unread");
        };

        assert!(!message.is_empty(), "{text}");
    }
}
