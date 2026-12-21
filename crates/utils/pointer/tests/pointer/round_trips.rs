// SPDX-License-Identifier: Apache-2.0
//! A pointer reads back as the steps that built it, and is read from its own text as itself.

use kinegraph_pointer::{Pointer, Step};
use proptest::collection::vec;
use proptest::prelude::{Strategy, any, prop_oneof};
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;

use crate::built::{one_at_a_time, texts};

/// Returns lists of up to six steps: keys of any characters, keys made of what the RFC escapes and what it escapes to, and any index.
fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        "(?s).{0,6}".prop_map(Step::Key),
        "[~/01]{0,6}".prop_map(Step::Key),
        any::<usize>().prop_map(Step::Index),
    ];
    vec(step, 0..6)
}

/// A pointer built from any keys and indexes reads back as them, is built alike at once and one step at a time, and is read from its own text as itself.
///
/// Scenario: 256 generated lists of steps each build a pointer with `of` and one with `key` and `index`; each pointer's steps are read back, and its text is parsed.
///
/// Expected behavior:
/// - the two builders build one pointer;
/// - its steps are the keys and the indexes that built it, as text, in their order;
/// - its text is read as the same pointer.
#[test]
fn a_pointer_reads_back_as_its_steps_and_is_read_from_its_text() {
    TestRunner::default()
        .run(&steps(), |steps| {
            let pointer = Pointer::of(&steps);
            prop_assert_eq!(&pointer, &one_at_a_time(&steps));
            prop_assert_eq!(pointer.steps().collect::<Vec<_>>(), texts(&steps));
            prop_assert_eq!(pointer.as_str().parse::<Pointer>(), Ok(pointer.clone()));
            Ok(())
        })
        .unwrap();
}

/// A step's text is unescaped as the RFC orders it, `~1` to `/` first and `~0` to `~` after, so `~01` is the key `~1`.
///
/// Scenario: the pointers `/~01`, `/~10` and `/~0~1` are parsed, and their steps read.
///
/// Expected behavior:
/// - `/~01` has the one step `~1`, and not `/`;
/// - `/~10` has the one step `/0`;
/// - `/~0~1` has the one step `~/`;
/// - each is what `key` builds from that step.
#[test]
fn a_step_reads_its_escapes_in_the_rfc_s_order() {
    for (text, step) in [("/~01", "~1"), ("/~10", "/0"), ("/~0~1", "~/")] {
        let pointer: Pointer = text.parse().unwrap();
        assert_eq!(pointer.steps().collect::<Vec<_>>(), [step], "{text}");
        assert_eq!(pointer, Pointer::root().key(step), "{text}");
    }
}
