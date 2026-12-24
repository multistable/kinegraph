// SPDX-License-Identifier: Apache-2.0
//! The parts of a record are given in the order of their kinds, then of their places, then of their names, each compared byte by byte as UTF-8, past ASCII too: the order is SQLite's `BINARY` collation's, which the port's suite, whose places are ASCII, cannot tell from another.

use at_once::at_once;
use kept_runs::{KeptParts, KeptRuns};
use runs::RunId;

use crate::files::in_memory;
use crate::made::{numbered, part, shop, start, write};

/// Places past ASCII, and two parts at one place, are given byte by byte, and then by their names.
///
/// Scenario: the run `a` is kept, and one write numbered 2 keeps, in a scrambled order, parts of the kind `tokens` at the places `😀`, `é`, `ab`, `a` and `Z`, two at the place `p` with the names `k2` and `k1`, and one of the kind `Tokens` at `z`; then the record is read whole.
///
/// Expected behavior:
/// - the kind `Tokens` comes before `run`, and `run` before `tokens`, as their first bytes are ordered;
/// - within `tokens`, the places are `Z`, `a`, `ab`, `p`, `p`, `é`, `😀`: an upper-case letter before a lower-case one, a text before the longer one that it opens, and a letter of two bytes before one of four, since each is compared by its UTF-8 bytes;
/// - the two at `p` are given by their names, `k1` before `k2`.
#[test]
fn parts_are_given_byte_by_byte_by_kind_place_and_name() {
    let tables = in_memory();
    let run = RunId("a".to_owned());
    at_once(tables.start(&shop(), &start("a", None)))
        .unwrap()
        .unwrap();
    let token = |name: &str, place: &str| part("tokens", name, place, 2);
    let scrambled = vec![
        token("t1", "😀"),
        token("t2", "é"),
        token("k2", "p"),
        token("t3", "ab"),
        part("Tokens", "u", "z", 2),
        token("t4", "a"),
        token("k1", "p"),
        token("t5", "Z"),
    ];
    at_once(tables.write(&shop(), &run, &write(2, scrambled)))
        .unwrap()
        .unwrap();

    assert_eq!(
        at_once(tables.parts(&shop(), &run, None)),
        Some(Ok(Some(KeptParts {
            number: numbered(2),
            parts: vec![
                part("Tokens", "u", "z", 2),
                part("run", "", "", 1),
                token("t5", "Z"),
                token("t4", "a"),
                token("t3", "ab"),
                token("k1", "p"),
                token("k2", "p"),
                token("t2", "é"),
                token("t1", "😀"),
            ],
        })))
    );
}
