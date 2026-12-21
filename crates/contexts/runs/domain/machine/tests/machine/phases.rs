// SPDX-License-Identifier: Apache-2.0
//! A firing's phase against foundations §2.3 and law L3: from pending, through running or not, to one settled phase, and never back.

use kinegraph_machine::{NotForward, Phase};

use crate::every;

/// The five settled phases.
const SETTLED: [Phase; 5] = [
    Phase::Succeeded,
    Phase::Failed,
    Phase::Skipped,
    Phase::UpstreamFailed,
    Phase::Cancelled,
];

/// Five phases are settled, and pending and running are not.
///
/// Scenario: each of the seven phases is asked whether it is settled.
///
/// Expected behavior:
/// - `succeeded`, `failed`, `skipped`, `upstream_failed` and `cancelled` are; `pending` and `running` are not.
#[test]
fn five_phases_are_settled() {
    let settled: Vec<Phase> = Phase::ALL
        .into_iter()
        .filter(|phase| phase.is_settled())
        .collect();
    assert_eq!(settled, SETTLED);
}

/// A phase moves only forward: from pending to running or to a settled phase, and from running to a settled phase.
///
/// Scenario: a firing in each of the seven phases is moved to each of the seven: 49 moves.
///
/// Expected behavior:
/// - the eleven forward moves give the phase moved to;
/// - the other 38, a settled phase to any, a phase to itself, and any back to pending or to running, are refused with both phases.
#[test]
fn a_phase_moves_only_forward() {
    let forward = |from: Phase, to: Phase| match from {
        Phase::Pending => to == Phase::Running || SETTLED.contains(&to),
        Phase::Running => SETTLED.contains(&to),
        Phase::Succeeded
        | Phase::Failed
        | Phase::Skipped
        | Phase::UpstreamFailed
        | Phase::Cancelled => false,
    };
    let mut moved = 0;
    for from in Phase::ALL {
        for to in Phase::ALL {
            let expected = if forward(from, to) {
                Ok(to)
            } else {
                Err(NotForward { from, to })
            };
            assert_eq!(from.move_to(to), expected, "{from:?} to {to:?}");
            moved += usize::from(expected.is_ok());
        }
    }
    assert_eq!(moved, 11);
}

/// Whatever a firing is asked to move to, it settles once: from pending, through running or not, to one settled phase, which then never changes.
///
/// Scenario: a pending firing is asked to move to each phase of each list of up to four phases, keeping the moves that are not refused: 2,801 lists.
///
/// Expected behavior:
/// - the phases that it passes through are pending, then running or not, then one settled phase or none;
/// - no move is taken once a phase is settled.
#[test]
fn a_firing_settles_once_whatever_it_is_asked_to_move_to() {
    let lists: Vec<Vec<Phase>> = (0..=4)
        .flat_map(|length| every(&Phase::ALL, length))
        .collect();
    assert_eq!(lists.len(), 2_801);
    for asked in lists {
        let mut passed = vec![Phase::Pending];
        for to in &asked {
            let from = *passed.last().unwrap();
            if let Ok(next) = from.move_to(*to) {
                assert!(
                    !from.is_settled(),
                    "{from:?} moved to {next:?} in {asked:?}"
                );
                passed.push(next);
            }
        }
        let once = match passed.as_slice() {
            [Phase::Pending] | [Phase::Pending, Phase::Running] => true,
            [Phase::Pending, last] | [Phase::Pending, Phase::Running, last] => last.is_settled(),
            _ => false,
        };
        assert!(once, "{passed:?} from {asked:?}");
    }
}
