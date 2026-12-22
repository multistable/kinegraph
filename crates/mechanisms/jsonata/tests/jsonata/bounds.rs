// SPDX-License-Identifier: Apache-2.0
//! The bounds of a text: the code points that it holds, and how deep its tree is, each taken at the bound and one past it.

use kinegraph_jsonata::{Bounds, Expression, Path, Refusal};

use crate::BOUNDS;
use crate::texts::{lists, within};

/// A text of as many code points as the bound is parsed, and one of one more is refused, however many bytes each holds.
///
/// Scenario: a text in a string literal, of 8,192 code points and of 8,193, first of a letter of one byte and then of one of two bytes.
///
/// Expected behavior:
/// - each text of 8,192 code points is parsed;
/// - each of 8,193 is refused as long, with the code points that it holds.
#[test]
fn a_text_is_refused_one_code_point_past_its_bound() {
    for letter in ["a", "é"] {
        let at = format!("\"{}\"", letter.repeat(BOUNDS.characters - 2));
        let past = format!("\"{}\"", letter.repeat(BOUNDS.characters - 1));

        assert_eq!(Expression::parse(&at, BOUNDS).err(), None, "{letter}");
        assert_eq!(
            Expression::parse(&past, BOUNDS).err(),
            Some(Refusal::Long {
                characters: BOUNDS.characters + 1
            }),
            "{letter}"
        );
    }
}

/// The length is weighed before the text is read: a text past it is refused as long, though it is no expression.
///
/// Scenario: a text of 8,193 code points, which opens a string literal and never closes it.
///
/// Expected behavior:
/// - it is refused as long, not as unread.
#[test]
fn a_text_past_its_length_is_refused_before_it_is_read() {
    let past = format!("\"{}", "a".repeat(BOUNDS.characters));

    assert_eq!(
        Expression::parse(&past, BOUNDS).err(),
        Some(Refusal::Long {
            characters: BOUNDS.characters + 1
        })
    );
}

/// An expression as deep as the bound is parsed, and one a level deeper is refused, in every form that nests.
///
/// Scenario: for each form that takes an operand, an expression built of it 64 deep and one built 65 deep: lists, a function's arguments, an object's values, a step's brackets, a chain of one operator, conditions, and the operator `-`.
///
/// Expected behavior:
/// - each expression 64 deep is parsed;
/// - each 65 deep is refused as deep.
#[test]
fn an_expression_is_refused_one_level_past_its_bound() {
    let built: [fn(usize) -> String; 7] = [
        lists,
        |depth| within("$string(", "1", ")", depth - 1),
        |depth| within("{\"k\": ", "1", "}", depth - 1),
        |depth| within("a[", "0", "]", depth - 1),
        |depth| format!("1{}", " & 1".repeat(depth - 1)),
        |depth| format!("{}1", "a ? 1 : ".repeat(depth - 1)),
        |depth| format!("{}1", "-".repeat(depth - 1)),
    ];

    for build in built {
        let at = build(BOUNDS.depth);
        let past = build(BOUNDS.depth + 1);

        assert_eq!(Expression::parse(&at, BOUNDS).err(), None, "{at}");
        assert_eq!(
            Expression::parse(&past, BOUNDS).err(),
            Some(Refusal::Deep),
            "{past}"
        );
    }
}

/// A path is held to the bounds of an expression, before it is asked whether it is a path at all.
///
/// Scenario: a text of 8,193 code points that is a path of one key, and an expression 65 deep that is no path.
///
/// Expected behavior:
/// - the first is refused as long;
/// - the second is refused as deep, not as no path.
#[test]
fn a_path_is_held_to_the_bounds_of_an_expression() {
    let long = "a".repeat(BOUNDS.characters + 1);

    assert_eq!(
        Path::parse(&long, BOUNDS).err(),
        Some(Refusal::Long {
            characters: BOUNDS.characters + 1
        })
    );
    assert_eq!(
        Path::parse(&lists(BOUNDS.depth + 1), BOUNDS).err(),
        Some(Refusal::Deep)
    );
}

/// The bounds are the caller's: a text is held to the numbers that its caller gives, whatever they are.
///
/// Scenario: bounds of 10 code points and 3 levels; a text of 10 code points and of 11; and an expression 3 deep and 4 deep.
///
/// Expected behavior:
/// - the first of each pair is parsed;
/// - the second is refused: as long, with the code points that it holds, and as deep.
#[test]
fn the_bounds_are_the_ones_that_the_caller_gives() {
    let small = Bounds {
        characters: 10,
        depth: 3,
    };
    assert_eq!(Expression::parse("\"abcdefgh\"", small).err(), None);
    assert_eq!(
        Expression::parse("\"abcdefghi\"", small).err(),
        Some(Refusal::Long { characters: 11 })
    );
    assert_eq!(Expression::parse(&lists(3), small).err(), None);
    assert_eq!(
        Expression::parse(&lists(4), small).err(),
        Some(Refusal::Deep)
    );
}
