// SPDX-License-Identifier: Apache-2.0
//! Law L5, over the generated cases of [`cases`](super::cases): which emission of a mounted process's work is taken, what becomes of one that is refused, and what one that is taken closes its firing on.

use graphs::Name;
use kinegraph_machine::job_key;
use proptest::test_runner::{TestCaseError, TestRunner};
use proptest::{prop_assert, prop_assert_eq};
use runs::state::TokenId;
use runs::{Command, Emitted, Occurrence, Phase, Reached, State, Taken};

use super::cases::{cases, steps};

/// Returns whether law 5 refuses `emitted` in the run of `state`, or its id was taken, read from the state alone: its firing is not one that runs; its port is none of a generated mounted process's, which alone emit; or an arrival that was taken had its id. That its payload does not pass is no such refusal: the emission is one that closes, so it is taken, on `failed` (types §2.5).
fn refused(emitted: &Emitted, state: &State) -> bool {
    let runs = (state.jobs.values()).any(|job| job.firing == emitted.firing)
        && state.firings.get(&emitted.firing).map(Reached::phase) == Some(Phase::Running);
    let id = emitted.id.clone();
    !runs
        || !["done", "left", "failed"].contains(&emitted.port.0.as_str())
        || state.taken.contains(&Taken::Arrival { id })
}

/// Returns whether the payload of `emitted` passes what its port takes: an object on `done`, any value on `left`, and on `failed` a `shop.busy`, the one error that the generated emissions hold and the kind states whole.
fn passes(emitted: &Emitted) -> bool {
    match emitted.port.0.as_str() {
        "done" => emitted.payload.is_object(),
        "failed" => emitted.payload["type"] == "shop.busy",
        _ => true,
    }
}

/// Holds that the step that took `emitted` in the run of `before`, to the state `after` with `commands`, closed its firing by one token, on the port and with the payload that law 5 and types §2.5 give, with the id that its emitter gave, and asked `cancel` for its job first.
fn closed(
    emitted: &Emitted,
    before: &State,
    after: &State,
    commands: &[Command],
) -> Result<(), TestCaseError> {
    let port = if passes(emitted) {
        emitted.port.clone()
    } else {
        Name("failed".to_owned())
    };
    let ports = [port.clone()].into();
    prop_assert_eq!(
        after.firings.get(&emitted.firing),
        Some(&Reached::Succeeded { ports })
    );
    let token = &after.tokens[before.tokens.len()];
    prop_assert_eq!(&token.id, &TokenId::Arrival(emitted.id.clone()));
    prop_assert_eq!((&token.node, &token.port), (&emitted.firing.node, &port));
    prop_assert_eq!(&token.tag, &emitted.firing.tag);
    if passes(emitted) {
        prop_assert_eq!(&token.payload, &emitted.payload);
    } else {
        prop_assert_eq!(&token.payload["type"], "emission.violated");
    }
    let of_its_own = (after.tokens.iter())
        .filter(|token| (&token.node, &token.tag) == (&emitted.firing.node, &emitted.firing.tag));
    prop_assert_eq!(of_its_own.count(), 1);
    let key = job_key(&after.run, &emitted.firing.node, &emitted.firing.tag);
    prop_assert!(!after.jobs.contains_key(&key));
    prop_assert_eq!(commands.first(), Some(&Command::Cancel { key }));
    Ok(())
}

/// Law L5: a firing takes at most one emission that closes it, and one that law 5 refuses, or whose id was taken, changes nothing, so its id is not taken either; one that is taken closes its firing.
///
/// Scenario: 256 generated cases, among whose occurrences are emissions of mounted processes, before their firings started, while they run and after they closed, on each port of the kind, on `failed` and on a port that it does not have, with payloads that pass and that do not, and with ids that repeat.
///
/// Expected behavior:
/// - an emission that is refused, or whose id was taken, gives the state that it was applied to, and asks for no command;
/// - each other ends its firing as succeeded, with its port alone active, or `failed` where its payload does not pass, by the one token of the firing, which has the id that the emitter gave; the job is open no more, and the step asks `cancel` for it first;
/// - over the cases, emissions of both sorts arrived.
#[test]
fn an_emission_closes_its_firing_or_changes_nothing() {
    let seen = std::cell::Cell::new((0_u32, 0_u32));
    TestRunner::default()
        .run(&cases(), |case| {
            let all = steps(&case.graph, &case.occurrences, None);
            for ((before, stepped), (occurrence, _)) in all.iter().zip(&case.occurrences).skip(1) {
                let (Some(before), Occurrence::Emitted(emitted)) = (before, occurrence) else {
                    continue;
                };
                let (changed_nothing, closing) = seen.get();
                if refused(emitted, before) {
                    prop_assert_eq!(&stepped.state, before);
                    prop_assert!(stepped.commands.is_empty());
                    seen.set((changed_nothing + 1, closing));
                } else {
                    closed(emitted, before, &stepped.state, &stepped.commands)?;
                    seen.set((changed_nothing, closing + 1));
                }
            }
            Ok(())
        })
        .unwrap();
    let (changed_nothing, closing) = seen.get();
    assert!(changed_nothing > 0 && closing > 0, "{:?}", seen.get());
}
