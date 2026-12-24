// SPDX-License-Identifier: Apache-2.0
//! A record's parts as a store keeps them, and a write of a record as its runner sends one (record §7).

use std::num::NonZeroU64;

use kinegraph_runs::Tag;
use kinegraph_runs::record::{PartKind, PartText, RecordWrite, Status};
use serde_json::Value;

use super::record_values as values;

/// Returns the JSON that a part's text writes.
fn json(part: &PartText) -> Value {
    serde_json::from_str(&part.text).unwrap()
}

/// A record's parts are the run's own fields, each firing and each token, each written as the record writes it, with its kind, its name, its place and the number that last changed it.
///
/// Scenario: the parts of a running run's record, with a pending firing of `pause`, a running one of `refund` and the token that `total` emitted, are made.
///
/// Expected behavior:
/// - there are four: `run`, two `firings` and one `tokens`, in that order;
/// - the run's name and place are empty; a firing's are its node, a space and its tag; the token's name is its id and its place twenty zeros;
/// - each text writes what the record writes of that part, and each `changed` is the part's own.
#[test]
fn a_record_s_parts_are_its_run_its_firings_and_its_tokens() {
    let record = values::record(values::running_run());
    let parts = record.parts();
    let token = values::token();

    assert_eq!(
        parts
            .iter()
            .map(|part| (
                part.kind.as_str(),
                part.name.as_str(),
                part.place.as_str(),
                part.changed.get()
            ))
            .collect::<Vec<_>>(),
        [
            ("run", "", "", 3),
            ("firings", "pause []", "pause []", 2),
            ("firings", "refund []", "refund []", 2),
            ("tokens", token.id.0.as_str(), "00000000000000000000", 2),
        ]
    );
    let written = serde_json::to_value(&record).unwrap();
    assert_eq!(
        parts.iter().map(json).collect::<Vec<_>>(),
        [
            written["run"].clone(),
            written["firings"][0].clone(),
            written["firings"][1].clone(),
            written["tokens"][0].clone(),
        ]
    );
}

/// The firings of one node stand together by their places, in the byte order of their tags, whatever the names of the nodes beside them; a token's place is its position in the record, so that the eleventh stands after the second.
///
/// Scenario: a record with firings of `a` under `[]` and `[0]` and of `a-b` and `a_` under `[]`, and eleven tokens, is made into parts; the places of each kind are sorted byte by byte.
///
/// Expected behavior:
/// - the firings stand as `a [0]`, `a []`, `a-b []`, `a_ []`: those of `a` first, in the byte order of their tags, where `0` comes before `]`;
/// - the tokens stand in the record's order.
#[test]
fn a_part_s_place_keeps_a_node_s_firings_together_and_tokens_in_their_order() {
    let mut record = values::record(values::running_run());
    let [pending, ..] = values::firings();
    let firing = |node: &str, tag: &str| {
        let mut firing = pending.clone();
        firing.node.0 = node.to_owned();
        firing.tag = Tag(tag.to_owned());
        firing
    };
    record.firings = vec![
        firing("a_", "[]"),
        firing("a-b", "[]"),
        firing("a", "[0]"),
        firing("a", "[]"),
    ];
    record.tokens = (0..11)
        .map(|index| {
            let mut token = values::token();
            token.id.0 = format!("token {index}");
            token
        })
        .collect();
    let parts = record.parts();
    let sorted = |kind: PartKind| {
        let mut of_kind: Vec<&PartText> = parts.iter().filter(|part| part.kind == kind).collect();
        of_kind.sort_by(|one, other| one.place.cmp(&other.place));
        of_kind
            .into_iter()
            .map(|part| part.name.clone())
            .collect::<Vec<_>>()
    };

    assert_eq!(
        sorted(PartKind::FIRINGS),
        ["a [0]", "a []", "a-b []", "a_ []"]
    );
    assert_eq!(
        sorted(PartKind::TOKENS),
        (0..11)
            .map(|index| format!("token {index}"))
            .collect::<Vec<_>>()
    );
}

/// A part's order is its kind, then its place, then its name, each compared byte by byte: a store gives a record's parts in that order.
///
/// Scenario: parts are made by hand: a token at place 1 named `t10` and one at place 0 named `t9`; two parts of a kind that no build names, at one place, named `b` and `a`; a firing of `é` and one of `z`; and the run's own part. They are sorted by their order.
///
/// Expected behavior:
/// - a part's order is its kind's name, its place and its name;
/// - they stand as the firing of `z`, then of `é`, whose first byte is the greater; then `a` and `b`, told apart by their names alone; then the run's part; then `t9`, at place 0, before `t10`, though `t10`'s name is the lesser.
#[test]
fn a_part_s_order_is_its_kind_then_its_place_then_its_name() {
    let part = |kind: PartKind, place: &str, name: &str| PartText {
        kind,
        name: name.to_owned(),
        place: place.to_owned(),
        changed: NonZeroU64::MIN,
        text: "{}".to_owned(),
    };
    let token =
        |position: u64, name: &str| part(PartKind::TOKENS, &format!("{position:020}"), name);
    let made_up = |name: &str| part(PartKind::new("made_up".to_owned()), "", name);
    let firing = |node: &str| {
        part(
            PartKind::FIRINGS,
            &format!("{node} []"),
            &format!("{node} []"),
        )
    };
    let mut parts = [
        token(1, "t10"),
        token(0, "t9"),
        made_up("b"),
        made_up("a"),
        firing("é"),
        firing("z"),
        part(PartKind::RUN, "", ""),
    ];
    parts.sort_by(|one, other| one.order().cmp(&other.order()));

    assert_eq!(
        token(1, "t10").order(),
        ("tokens", "00000000000000000001", "t10")
    );
    assert_eq!(
        parts
            .iter()
            .map(|part| part.name.as_str())
            .collect::<Vec<_>>(),
        ["z []", "é []", "a", "b", "", "t9", "t10"]
    );
}

/// A write holds the record's number and each part changed after the last write that its runner knows was made, and says whether the record shows the run ended.
///
/// Scenario: writes are made of a running run's record, whose run changed at 3 and whose firings and token at 2: with no write known, after 2 and after 3. Then of the records of a pending run, and of a completed, a failed and a cancelled one.
///
/// Expected behavior:
/// - with no write known, the write holds every part; after 2, the run's own fields alone; after 3, nothing; each is numbered 3 and ends nothing;
/// - the pending run's write ends nothing; each ended run's write ends the run.
#[test]
fn a_write_holds_what_changed_after_the_last_and_says_whether_the_run_ended() {
    let record = values::record(values::running_run());
    let kinds = |after: Option<u64>| {
        let write = RecordWrite::of(&record, after.and_then(NonZeroU64::new));
        (
            write.number.get(),
            write
                .parts
                .iter()
                .map(|part| part.kind.as_str().to_owned())
                .collect::<Vec<_>>(),
            write.ends,
        )
    };
    let pending = values::run(Status::Pending, Vec::new());

    assert_eq!(
        [kinds(None), kinds(Some(2)), kinds(Some(3))],
        [
            (
                3,
                vec![
                    "run".to_owned(),
                    "firings".to_owned(),
                    "firings".to_owned(),
                    "tokens".to_owned()
                ],
                false
            ),
            (3, vec!["run".to_owned()], false),
            (3, Vec::new(), false),
        ]
    );
    assert!(!RecordWrite::of(&values::record(pending), None).ends);
    for ended in values::ended_runs() {
        assert!(RecordWrite::of(&values::record(ended), None).ends);
    }
}
