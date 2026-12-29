// SPDX-License-Identifier: Apache-2.0
//! What the adapter keeps and reads back that the ports' suites do not hold: a part by its own `changed`; the parts of a record in the order of their kinds, then of their places, then of their names, each compared byte by byte past ASCII too, whatever the database's own collation; and a `started` that nests as deep as what is read may.

use kept_runs::{KeptParts, KeptRuns, NotRead};
use kept_starts::KeptStarts;
use runs::Occurrence;

use crate::made::{numbered, part, shop, start, write};
use crate::place::{database, run};
use crate::store::{planted, run_of, store};

/// A part that a write carries is kept where its `changed` is greater than the one held under its kind and its name, and else the one held stays, whatever the write's number is.
///
/// Scenario: the run `a` is kept, and its write numbered 3 keeps the token `t` at the place `0`, changed at 3, and the token `u`, changed at 2; its write numbered 4 carries `t` at the place `1` changed at 2, `u` at the place `1` changed at 2, and `v` changed at 2; then the record is read whole.
///
/// Expected behavior:
/// - both writes are made, and the record is numbered 4;
/// - `t` and `u` stand as the write numbered 3 kept them, and `v` is kept.
#[test]
fn a_part_changed_no_later_than_the_one_held_is_not_kept() {
    let Some(place) = database("changed") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, a) = (shop(), run_of("a"));
        tables.start(&space, &start("a", None)).await.unwrap();
        let token = |name: &str, place: &str, changed| part("tokens", name, place, changed);
        let third = write(3, vec![token("t", "0", 3), token("u", "0", 2)]);
        let fourth = write(
            4,
            vec![token("t", "1", 2), token("u", "1", 2), token("v", "0", 2)],
        );

        assert_eq!(
            [
                tables.write(&space, &a, &third).await,
                tables.write(&space, &a, &fourth).await,
            ],
            [Ok(()), Ok(())]
        );
        assert_eq!(
            tables.parts(&space, &a, None).await,
            Ok(Some(KeptParts {
                number: numbered(4),
                parts: vec![
                    part("run", "", "", 1),
                    token("t", "0", 3),
                    token("u", "0", 2),
                    token("v", "0", 2),
                ],
            }))
        );
    });
}

/// Places past ASCII, and two parts at one place, are given byte by byte, and then by their names.
///
/// Scenario: the run `a` is kept, and one write numbered 2 keeps, in a scrambled order, parts of the kind `tokens` at the places `😀`, `é`, `ab`, `a` and `Z`, two at the place `p` with the names `k2` and `K1`, and one of the kind `Tokens` at `z`; then the record is read whole.
///
/// Expected behavior:
/// - the kind `Tokens` comes before `run`, and `run` before `tokens`, as their first bytes are ordered;
/// - within `tokens`, the places are `Z`, `a`, `ab`, `p`, `p`, `é`, `😀`, each compared by its UTF-8 bytes;
/// - the two at `p` are given by their names, `K1` before `k2`.
#[test]
fn parts_are_given_byte_by_byte_by_kind_place_and_name() {
    let Some(place) = database("in_order") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, a) = (shop(), run_of("a"));
        tables.start(&space, &start("a", None)).await.unwrap();
        let token = |name: &str, place: &str| part("tokens", name, place, 2);
        let scrambled = vec![
            token("t1", "😀"),
            token("t2", "é"),
            token("k2", "p"),
            token("t3", "ab"),
            part("Tokens", "u", "z", 2),
            token("t4", "a"),
            token("K1", "p"),
            token("t5", "Z"),
        ];
        let written = tables.write(&space, &a, &write(2, scrambled)).await;

        assert_eq!(written, Ok(()));
        assert_eq!(
            tables.parts(&space, &a, None).await,
            Ok(Some(KeptParts {
                number: numbered(2),
                parts: vec![
                    part("Tokens", "u", "z", 2),
                    part("run", "", "", 1),
                    token("t5", "Z"),
                    token("t4", "a"),
                    token("t3", "ab"),
                    token("K1", "p"),
                    token("k2", "p"),
                    token("t2", "é"),
                    token("t1", "😀"),
                ],
            }))
        );
    });
}

/// A `started` is read back where its text nests as deep as [`nesting::DEEPEST`] and holds one occurrence alone, and is unreadable otherwise.
///
/// Scenario: on the run `a`, its `started` is written in turn as the occurrence of its start with an input of lists, each in the next, around the number 1: one list fewer than `nesting::DEEPEST`, so that the text nests `nesting::DEEPEST` deep; and `nesting::DEEPEST` lists, so that it nests one level more; then as the first of the two followed by `x`. Each time, what the start was kept with is read.
///
/// Expected behavior:
/// - the text that nests `nesting::DEEPEST` deep is read back as the start's own;
/// - the text that nests one level more, and the one followed by `x`, are unreadable.
#[test]
fn a_started_nested_past_the_deepest_or_followed_by_more_is_unreadable() {
    let Some(place) = database("nested") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let (space, a) = (shop(), run_of("a"));
        tables.start(&space, &start("a", None)).await.unwrap();
        let nested = |lists: usize| {
            let mut started = start("a", None).started;
            started.input =
                (0..lists).fold(serde_json::json!(1), |inner, _| serde_json::json!([inner]));
            let text = serde_json::to_string(&Occurrence::Started(started.clone())).unwrap();
            (text, started)
        };
        let (deepest, started) = nested(nesting::DEEPEST - 1);
        let (past, _) = nested(nesting::DEEPEST);
        let mut read = Vec::new();
        for text in [&deepest, &past, &format!("{deepest}x")] {
            let written = format!("UPDATE @runs_started SET started = '{text}'");
            planted(&place, &pool, &[&written]).await;
            let answer = tables.written(&space, &a).await;
            read.push(answer.map(|written| written.unwrap().started));
        }

        assert_eq!(
            read,
            [
                Ok(started),
                Err(NotRead::Unreadable),
                Err(NotRead::Unreadable)
            ]
        );
    });
}
