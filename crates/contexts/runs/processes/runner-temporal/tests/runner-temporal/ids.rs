// SPDX-License-Identifier: Apache-2.0
//! The ids that the runner gives Temporal (Temporal runner §2, §4, §6): a run's program's, a mounted process's program's, an activity's from a key, a write of the record's from a step, and a write's or a reading's of a snapshot's piece.

use std::num::NonZeroU64;

use kinegraph_runner_temporal::{ActivityId, ProgramId};
use runs::{Command, Ended, FinishKey, JobKey, RunId, TimerKey};
use serde_json::json;

use crate::{attempt_of, instant, run, shop};

/// The SHA-256 of the empty text, in lower-case hexadecimal: what `printf '' | shasum -a 256` writes.
const OF_NOTHING: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

/// The SHA-256 of `abc`, in lower-case hexadecimal: what `printf abc | shasum -a 256` writes.
const OF_ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

/// Returns the number `number`, which is not 0.
fn numbered(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

/// Returns whether `text` is `length` lower-case hexadecimal digits.
fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .chars()
            .all(|digit| matches!(digit, '0'..='9' | 'a'..='f'))
}

/// A run's program's id is its space's name, `/` and its run's id.
///
/// Scenario: the ids of the programs of two runs of the space `shop` are made.
///
/// Expected behavior:
/// - each id is `shop/` and the run's id;
/// - the two ids differ.
#[test]
fn a_program_s_id_is_its_space_a_slash_and_its_run_s_id() {
    let other = RunId("0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a52".to_owned());
    let first = ProgramId::of(&shop(), &run());
    let second = ProgramId::of(&shop(), &other);
    assert_eq!(first.as_str(), "shop/0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a51");
    assert_eq!(second.as_str(), "shop/0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a52");
}

/// A mounted process's program's id is its run's program's id, `/`, and the SHA-256 of its job's key in lower-case hexadecimal, so that a key of any characters and of any length makes one.
///
/// Scenario: the ids are made of the empty key and of the key `abc`, of a run of the space `shop`.
///
/// Expected behavior:
/// - each id is the id of the run's program, `/`, and the key's SHA-256, in 64 lower-case hexadecimal digits.
#[test]
fn a_mounted_process_s_program_s_id_is_its_run_s_program_s_a_slash_and_its_job_s_key_hashed() {
    let rows = [("", OF_NOTHING), ("abc", OF_ABC)];
    for (key, hashed) in rows {
        let made = ProgramId::mounted(&shop(), &run(), &JobKey(key.to_owned()));
        let id = format!("shop/0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a51/{hashed}");
        assert_eq!(made.as_str(), id, "{key:?}");
    }
}

/// A command's activity's id is the SHA-256 of its key's text, in lower-case hexadecimal.
///
/// Scenario: the ids of the empty key and of the key `abc` are made.
///
/// Expected behavior:
/// - each id is its key's SHA-256, in 64 lower-case hexadecimal digits.
#[test]
fn a_key_s_id_is_the_sha_256_of_its_text_in_lower_case_hexadecimal() {
    let rows = [("", OF_NOTHING), ("abc", OF_ABC)];
    for (key, id) in rows {
        assert_eq!(ActivityId::of_key(key).as_str(), id, "{key:?}");
    }
}

/// A key of any characters and of any length gives an id of 64 hexadecimal digits, and two keys give two ids.
///
/// Scenario: the ids are made of keys of a slash, of a key as the machine writes one, the canonical form of the list of its parts, of a run whose id came from outside it with quotes and `#` in it, of letters outside ASCII, of a control character, and of 100,000 characters.
///
/// Expected behavior:
/// - each id is 64 lower-case hexadecimal digits;
/// - no two ids are equal.
#[test]
fn a_key_of_any_characters_gives_sixty_four_hexadecimal_digits() {
    let long = "k".repeat(100_000);
    let keys = [
        "/",
        r#"[["order#42 \"from outside\"",["refund",[]]],1]"#,
        "é😀",
        "\u{0}\n",
        long.as_str(),
    ];
    let ids: Vec<String> = keys
        .iter()
        .map(|key| ActivityId::of_key(key).as_str().to_owned())
        .collect();
    for (key, id) in keys.iter().zip(&ids) {
        assert!(is_hex(id, 64), "{key:?}: {id}");
    }
    for (at, id) in ids.iter().enumerate() {
        assert!(!ids.iter().skip(at + 1).any(|other| other == id), "{id}");
    }
}

/// A write of the record's id is `record/`, the step's number, `/`, and the SHA-256 of the canonical form of the step's commands, in lower-case hexadecimal, 64 digits.
///
/// Scenario: the ids are made of a step with no command, and of a step whose one command is a timer, whose canonical forms are `[]` and `[{"at":"2026-12-25T00:00:00Z","command":"set_timer","key":"k"}]`, and whose SHA-256 are what `printf '[]' | shasum -a 256` writes and the same of that second text.
///
/// Expected behavior:
/// - each id holds the step's number and the whole SHA-256 of that text.
#[test]
fn a_record_write_s_id_holds_the_step_s_number_and_the_digest_of_its_commands() {
    let timer = Command::SetTimer {
        key: TimerKey("k".to_owned()),
        at: instant("2026-12-25T00:00:00Z"),
    };
    let rows = [
        (
            1,
            Vec::new(),
            "record/1/4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945",
        ),
        (
            7,
            vec![timer],
            "record/7/99eb1b5e301f5c055166d38aed52d0d4d50cd1606bb011464831fd52e0de4f30",
        ),
    ];
    for (step, commands, id) in rows {
        let made = ActivityId::record_write(numbered(step), &commands);
        assert_eq!(made.as_str(), id);
    }
}

/// Two commands of a step swapped give another digest, and the same commands at another step give the same digest under another number.
///
/// Scenario: a step's commands are an attempt at the refund, a timer and the run's end; the ids are made of them in that order, of the first two swapped, of the same order again, and of the same order at another step.
///
/// Expected behavior:
/// - the same commands in the same order give the same id;
/// - the first two swapped give another digest;
/// - another step's number gives the same digest after another number;
/// - the digest is 64 lower-case hexadecimal digits.
#[test]
fn two_commands_swapped_give_another_digest() {
    let refund = Command::Run(attempt_of("shop.refund"));
    let timer = Command::SetTimer {
        key: TimerKey("pause/main".to_owned()),
        at: instant("2027-01-24T09:30:00Z"),
    };
    let finish = Command::Finish {
        key: FinishKey("finish".to_owned()),
        ended: Ended::Completed {
            output: json!({"refund_id": "r-1"}),
        },
    };
    let id = |step: u64, commands: &[Command]| {
        let made = ActivityId::record_write(numbered(step), commands);
        made.as_str().to_owned()
    };
    let issued = [refund.clone(), timer.clone(), finish.clone()];
    let swapped = [timer, refund, finish];

    let digest = |id: &str| id.rsplit('/').next().unwrap().to_owned();
    assert_eq!(id(3, &issued), id(3, &issued));
    assert_ne!(digest(&id(3, &issued)), digest(&id(3, &swapped)));
    assert_eq!(digest(&id(3, &issued)), digest(&id(4, &issued)));
    assert!(id(4, &issued).starts_with("record/4/"));
    assert!(is_hex(&digest(&id(3, &issued)), 64));
}

/// A snapshot's piece's write and reading have ids of the snapshot's number and the piece's.
///
/// Scenario: the ids of the write and of the reading of pieces of two snapshots are made.
///
/// Expected behavior:
/// - a write's id is `snapshot/`, the snapshot's number, `/` and the piece's;
/// - a reading's id is `snapshot-read/` and the same two numbers.
#[test]
fn a_piece_s_write_and_reading_have_ids_of_the_snapshot_s_number_and_the_piece_s() {
    let rows = [
        (1, 1, "snapshot/1/1", "snapshot-read/1/1"),
        (2, 12, "snapshot/2/12", "snapshot-read/2/12"),
    ];
    for (snapshot, piece, write, read) in rows {
        let (snapshot, piece) = (numbered(snapshot), numbered(piece));
        assert_eq!(ActivityId::piece_write(snapshot, piece).as_str(), write);
        assert_eq!(ActivityId::piece_read(snapshot, piece).as_str(), read);
    }
}

/// The reading of a run's written start has one id, which no key's id or write's id takes.
///
/// Scenario: the id of the reading of a start is made.
///
/// Expected behavior:
/// - it is `start-read`;
/// - no key's id is `start-read`, since a key's id is 64 hexadecimal digits.
#[test]
fn the_reading_of_a_start_has_the_id_start_read() {
    let id = ActivityId::start_read();
    assert_eq!(id.as_str(), "start-read");
    assert!(!is_hex(id.as_str(), 64));
}
