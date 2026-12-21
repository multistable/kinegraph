// SPDX-License-Identifier: Apache-2.0
//! A step's text is read as an index only as RFC 6901 writes one: `0`, or digits with no sign and no leading zero.

use kinegraph_pointer::{Pointer, array_index};
use proptest::prelude::any;
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;

/// Each index, written as a step, is read back as that index.
///
/// Scenario: 256 generated indexes are each built into a pointer, and its one step is read as an index; then `0`, and the most that `usize` holds, are read.
///
/// Expected behavior:
/// - each step is read as the index that built it;
/// - `0` is read as 0, and the most that `usize` holds as itself.
#[test]
fn an_index_written_as_a_step_is_read_back() {
    TestRunner::default()
        .run(&any::<usize>(), |index| {
            let step = Pointer::root().index(index).steps().next().unwrap();
            prop_assert_eq!(array_index(&step), Some(index));
            Ok(())
        })
        .unwrap();
    assert_eq!(array_index("0"), Some(0));
    assert_eq!(array_index(&usize::MAX.to_string()), Some(usize::MAX));
}

/// A text that is no index as the RFC writes one is read as none: one with a sign, a leading zero, any other character, or past what `usize` holds, and `-`.
///
/// Scenario: the empty text, `00`, `01`, `+1`, `-1`, `-`, `1a`, ` 1`, `1 `, `١`, and the number one past the most that `usize` holds are each read as an index.
///
/// Expected behavior:
/// - each is read as no index.
#[test]
fn a_text_that_the_rfc_writes_as_no_index_is_none() {
    let past = (u128::try_from(usize::MAX).unwrap() + 1).to_string();
    let texts = [
        "", "00", "01", "+1", "-1", "-", "1a", " 1", "1 ", "١", &past,
    ];
    for text in texts {
        assert_eq!(array_index(text), None, "{text}");
    }
}

/// A step is read as an index by its text alone, whether a key or an index built it.
///
/// Scenario: the pointer `/0/01/a` is parsed, and each of its steps is read as an index.
///
/// Expected behavior:
/// - `0` is the index 0;
/// - `01` and `a` are no index.
#[test]
fn a_step_is_read_as_an_index_by_its_text_alone() {
    let pointer: Pointer = "/0/01/a".parse().unwrap();
    let read: Vec<_> = pointer.steps().map(|step| array_index(&step)).collect();
    assert_eq!(read, [Some(0), None, None]);
}
