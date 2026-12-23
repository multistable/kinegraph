// SPDX-License-Identifier: Apache-2.0
//! A stand-in's `error`, held to what an attempt of its node can fail with (scenario §2, errors §5).

use check::Effect;
use graphs::FailsAnAttempt;
use machine::details_violated;
use pointer::Pointer;
use rehearsals::Unfit;
use runs::Failure;

/// Returns nothing where `failure`, the `error` at `at`, is one that an attempt at `effect`'s work can fail with, and else its `error_refused`: with no violation where its error type is not one of those, and with the violation of its details, counted from the failure, where they do not pass (errors §5).
///
/// Of which kinds an attempt can fail with a type is the published language's to say ([`graphs::ErrorType::fails_an_attempt`]), and whether the details pass is the machine's ([`details_violated`]), which judges a failure of a run the same way: the reader states neither again.
pub(super) fn refused(effect: &Effect, failure: &Failure, at: Pointer) -> Option<Unfit> {
    let error_type = &failure.error.error_type;
    let of_its_kind = match error_type.fails_an_attempt() {
        FailsAnAttempt::OfEveryKind => true,
        FailsAnAttempt::OfAKindThatStatesIt => effect.failures().contains_key(error_type),
        // The check refuses a kind that states `connection` in this build, so no checked kind takes one.
        FailsAnAttempt::OfAKindThatTakesAConnection | FailsAnAttempt::OfNoKind => false,
    };
    if !of_its_kind {
        return Some(Unfit::ErrorRefused {
            at,
            violation: None,
        });
    }
    let violation = details_violated(effect, &failure.error)?;
    Some(Unfit::ErrorRefused {
        at,
        violation: Some(violation),
    })
}
